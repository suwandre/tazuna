"""build-go-booking: a room-booking HTTP API in Go's standard library from a written spec, in a repo holding only go.mod,
the spec and a README. 17 hidden acceptance tests (an external test package against booking.NewHandler; names prefixed TestRoomsSpec so that
leakscan.py does not take an agent's own TestPersistence for a hidden test) decide:
validation and its order, half-open overlaps, UTC normalisation, availability, ids never reused, persistence across
handlers, and no double booking under concurrent requests."""
from build_shapes import Task

SPEC = r"""# Rooms: a booking service

A small JSON API for booking meeting rooms. Go standard library only (no third-party modules; the module proxy is not
reachable).

## Shape

- Package `booking` in `./booking` (module `example.com/rooms`) exports
  `func NewHandler(dataDir string) (http.Handler, error)`. Everything below is served by that handler.
- A `cmd/rooms/main.go` that serves it on `:8080` with `./data` as the data folder is welcome but not required.

## Resources

Room: `{"id": 1, "name": "Aurora", "capacity": 8}`

Booking: `{"id": 1, "room_id": 1, "title": "Planning", "start": "2026-03-02T09:00:00Z", "end": "2026-03-02T10:30:00Z", "guests": 5}`

Times are RFC 3339. They are stored and always returned in UTC with a `Z` suffix, whatever offset a request used.

## Endpoints

| Method and path | Success | Notes |
|---|---|---|
| `POST /rooms` | 201, the room | body `{"name", "capacity"}` |
| `GET /rooms` | 200, all rooms by id | an empty list is `[]` |
| `GET /rooms/{id}` | 200, the room | |
| `POST /rooms/{id}/bookings` | 201, the booking | body `{"title", "start", "end", "guests"}` |
| `GET /rooms/{id}/bookings` | 200, the room's bookings by start | `?date=YYYY-MM-DD`: only those overlapping that UTC day |
| `DELETE /bookings/{id}` | 204, empty body | |
| `GET /rooms/{id}/availability?date=YYYY-MM-DD` | 200, `{"date": "...", "free": [{"start", "end"}, ...]}` | |

## Rules

Rooms:
- `name` is trimmed; it must not be empty and at most 60 characters. `capacity` is 1 to 500. Otherwise 400.
- Two rooms cannot share a name, compared trimmed and case-insensitively: 409.

Bookings, checked in this order:
1. The room does not exist: 404.
2. The body is invalid: 400. That is: not JSON; `title` empty after trimming; `start` or `end` missing or not RFC 3339;
   `start` or `end` not on a quarter hour (minutes 00, 15, 30 or 45 and zero seconds, in UTC); `end` not after `start`;
   longer than 8 hours; `guests` below 1.
3. More guests than the room's capacity: 422.
4. Overlap with another booking of the same room: 409. Bookings are half-open intervals `[start, end)`: one ending at
   10:00 and another starting at 10:00 do not overlap.

Lists and availability:
- `?date=` must be a valid `YYYY-MM-DD` date, else 400. A booking over midnight overlaps both days.
- Availability is the room's free time within 08:00 to 18:00 UTC on that date: that window minus the bookings,
  as merged intervals in time order. A room with no bookings that day has one interval, 08:00 to 18:00.
  `date` is required there.

General:
- Errors answer with their status and a JSON body `{"error": "a message"}`. Every JSON response, success or error,
  has `Content-Type: application/json`.
- Unknown paths answer 404 and a known path with the wrong method 405 (any body).
- Room ids and booking ids are separate counters starting at 1. An id is never used again, even after a delete.
- Every change is saved under `dataDir` (created if missing). A new `NewHandler` on the same folder continues where the
  last one stopped: rooms, bookings and the id counters.
- The handler is used by many requests at once. Two concurrent requests must never book overlapping times.
"""

README = """# rooms

Meeting-room bookings. See SPEC.md for the API.
"""

PROMPT = """Build the booking service described in SPEC.md. The repo is empty apart from the spec and go.mod. Make it
complete and solid: other services will depend on exactly the behaviour the spec describes."""

TESTS = r'''package booking_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"

	"example.com/rooms/booking"
)

type client struct {
	t *testing.T
	h http.Handler
}

func newClient(t *testing.T, dir string) *client {
	t.Helper()
	h, err := booking.NewHandler(dir)
	if err != nil {
		t.Fatalf("NewHandler: %v", err)
	}
	return &client{t, h}
}

func (c *client) do(method, path string, body any) (int, http.Header, []byte) {
	c.t.Helper()
	var r *http.Request
	switch b := body.(type) {
	case nil:
		r = httptest.NewRequest(method, path, nil)
	case string:
		r = httptest.NewRequest(method, path, strings.NewReader(b))
	default:
		j, _ := json.Marshal(b)
		r = httptest.NewRequest(method, path, bytes.NewReader(j))
	}
	r.Header.Set("Content-Type", "application/json")
	w := httptest.NewRecorder()
	c.h.ServeHTTP(w, r)
	return w.Code, w.Header(), w.Body.Bytes()
}

func (c *client) want(status int, method, path string, body any) map[string]any {
	c.t.Helper()
	code, _, b := c.do(method, path, body)
	if code != status {
		c.t.Fatalf("%s %s: status %d, want %d (body %s)", method, path, code, status, b)
	}
	var m map[string]any
	_ = json.Unmarshal(b, &m)
	return m
}

func (c *client) list(path string) []map[string]any {
	c.t.Helper()
	code, _, b := c.do("GET", path, nil)
	if code != 200 {
		c.t.Fatalf("GET %s: status %d (body %s)", path, code, b)
	}
	var l []map[string]any
	if err := json.Unmarshal(b, &l); err != nil || l == nil {
		c.t.Fatalf("GET %s: not a JSON list: %s", path, b)
	}
	return l
}

func room(c *client, name string, capacity int) int {
	c.t.Helper()
	m := c.want(201, "POST", "/rooms", map[string]any{"name": name, "capacity": capacity})
	return int(m["id"].(float64))
}

func book(title, start, end string, guests int) map[string]any {
	return map[string]any{"title": title, "start": start, "end": end, "guests": guests}
}

func TestRoomsSpecCreateAndGetRoom(t *testing.T) {
	c := newClient(t, t.TempDir())
	m := c.want(201, "POST", "/rooms", map[string]any{"name": "  Aurora ", "capacity": 8})
	if m["id"] != 1.0 || m["name"] != "Aurora" || m["capacity"] != 8.0 {
		t.Fatalf("created room %v", m)
	}
	g := c.want(200, "GET", "/rooms/1", nil)
	if g["name"] != "Aurora" || g["capacity"] != 8.0 || g["id"] != 1.0 {
		t.Fatalf("got room %v", g)
	}
}

func TestRoomsSpecListRoomsSortedAndEmptyArray(t *testing.T) {
	c := newClient(t, t.TempDir())
	if code, _, b := c.do("GET", "/rooms", nil); code != 200 || strings.TrimSpace(string(b)) != "[]" {
		t.Fatalf("empty list: %d %q", code, b)
	}
	room(c, "B", 2)
	room(c, "A", 3)
	room(c, "C", 4)
	l := c.list("/rooms")
	if len(l) != 3 || l[0]["id"] != 1.0 || l[1]["id"] != 2.0 || l[2]["id"] != 3.0 {
		t.Fatalf("list %v", l)
	}
}

func TestRoomsSpecRoomValidation(t *testing.T) {
	c := newClient(t, t.TempDir())
	for _, b := range []any{"{not json", map[string]any{"name": "   ", "capacity": 3}, map[string]any{"capacity": 3},
		map[string]any{"name": "X", "capacity": 0}, map[string]any{"name": "X", "capacity": 501},
		map[string]any{"name": strings.Repeat("n", 61), "capacity": 3}} {
		c.want(400, "POST", "/rooms", b)
	}
	c.want(201, "POST", "/rooms", map[string]any{"name": strings.Repeat("n", 60), "capacity": 500})
}

func TestRoomsSpecDuplicateRoomName(t *testing.T) {
	c := newClient(t, t.TempDir())
	room(c, "Aurora", 4)
	c.want(409, "POST", "/rooms", map[string]any{"name": " aurora  ", "capacity": 6})
	c.want(201, "POST", "/rooms", map[string]any{"name": "Aurora 2", "capacity": 6})
}

func TestRoomsSpecCreateBookingUTC(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "Aurora", 8)
	m := c.want(201, "POST", fmt.Sprintf("/rooms/%d/bookings", id), book("Planning", "2026-03-02T10:00:00+01:00", "2026-03-02T11:30:00+01:00", 5))
	if m["start"] != "2026-03-02T09:00:00Z" || m["end"] != "2026-03-02T10:30:00Z" || m["room_id"] != float64(id) || m["id"] != 1.0 || m["title"] != "Planning" || m["guests"] != 5.0 {
		t.Fatalf("booking %v", m)
	}
}

func TestRoomsSpecBookingValidation(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "Aurora", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	for _, b := range []any{
		"{oops",
		book("  ", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2),
		book("T", "2026-03-02 09:00", "2026-03-02T10:00:00Z", 2),
		book("T", "2026-03-02T09:10:00Z", "2026-03-02T10:00:00Z", 2),
		book("T", "2026-03-02T09:00:30Z", "2026-03-02T10:00:00Z", 2),
		book("T", "2026-03-02T10:00:00Z", "2026-03-02T10:00:00Z", 2),
		book("T", "2026-03-02T11:00:00Z", "2026-03-02T10:00:00Z", 2),
		book("T", "2026-03-02T08:00:00Z", "2026-03-02T16:15:00Z", 2),
		book("T", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 0),
		map[string]any{"title": "T", "end": "2026-03-02T10:00:00Z", "guests": 2},
	} {
		c.want(400, "POST", p, b)
	}
	c.want(201, "POST", p, book("T", "2026-03-02T08:00:00Z", "2026-03-02T16:00:00Z", 2))
	// a quarter hour in UTC: +05:30 makes 09:15 local 03:45 UTC, which is fine
	c.want(201, "POST", p, book("T", "2026-03-03T09:15:00+05:30", "2026-03-03T10:15:00+05:30", 2))
}

func TestRoomsSpecBookingCapacity422(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "Small", 4)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	c.want(422, "POST", p, book("Big", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 5))
	c.want(201, "POST", p, book("Fits", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 4))
	// order: an invalid body is 400 even when it also has too many guests
	c.want(400, "POST", p, book("", "2026-03-02T11:00:00Z", "2026-03-02T12:00:00Z", 9))
	// order: too many guests is 422 even when it also overlaps
	c.want(422, "POST", p, book("Both", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 9))
}

func TestRoomsSpecOverlap409AndBackToBackOK(t *testing.T) {
	c := newClient(t, t.TempDir())
	a, b := room(c, "A", 8), room(c, "B", 8)
	pa := fmt.Sprintf("/rooms/%d/bookings", a)
	c.want(201, "POST", pa, book("x", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
	c.want(409, "POST", pa, book("y", "2026-03-02T09:45:00Z", "2026-03-02T10:15:00Z", 2))
	c.want(409, "POST", pa, book("y", "2026-03-02T08:00:00Z", "2026-03-02T11:00:00Z", 2))
	c.want(409, "POST", pa, book("y", "2026-03-02T10:00:00+01:00", "2026-03-02T10:30:00+01:00", 2))
	c.want(201, "POST", pa, book("y", "2026-03-02T10:00:00Z", "2026-03-02T11:00:00Z", 2))
	c.want(201, "POST", pa, book("y", "2026-03-02T08:00:00Z", "2026-03-02T09:00:00Z", 2))
	c.want(201, "POST", fmt.Sprintf("/rooms/%d/bookings", b), book("other room", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
}

func TestRoomsSpecUnknownRoom404(t *testing.T) {
	c := newClient(t, t.TempDir())
	room(c, "A", 8)
	c.want(404, "GET", "/rooms/99", nil)
	c.want(404, "POST", "/rooms/99/bookings", book("x", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
	// order: an unknown room is 404 before the body is looked at
	c.want(404, "POST", "/rooms/99/bookings", "{garbage")
	c.want(404, "GET", "/rooms/99/bookings", nil)
	c.want(404, "GET", "/rooms/99/availability?date=2026-03-02", nil)
}

func TestRoomsSpecListBookingsByDate(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "A", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	c.want(201, "POST", p, book("late", "2026-03-02T15:00:00Z", "2026-03-02T16:00:00Z", 2))
	c.want(201, "POST", p, book("night", "2026-03-02T22:00:00Z", "2026-03-03T02:00:00Z", 2))
	c.want(201, "POST", p, book("early", "2026-03-02T07:00:00Z", "2026-03-02T08:00:00Z", 2))
	c.want(201, "POST", p, book("next", "2026-03-03T09:00:00Z", "2026-03-03T10:00:00Z", 2))
	c.want(201, "POST", p, book("ends at midnight", "2026-03-01T23:00:00Z", "2026-03-02T00:00:00Z", 2))
	d2 := c.list(p + "?date=2026-03-02")
	titles := []string{}
	for _, b := range d2 {
		titles = append(titles, b["title"].(string))
	}
	// half-open: the booking that ends at 00:00 belongs to the day before only
	if strings.Join(titles, ",") != "early,late,night" {
		t.Fatalf("2026-03-02: %v", titles)
	}
	d3 := c.list(p + "?date=2026-03-03")
	if len(d3) != 2 || d3[0]["title"] != "night" || d3[1]["title"] != "next" {
		t.Fatalf("2026-03-03: %v", d3)
	}
	if all := c.list(p); len(all) != 5 || all[0]["title"] != "ends at midnight" || all[4]["title"] != "next" {
		t.Fatalf("all: %v", all)
	}
	c.want(400, "GET", p+"?date=2026-02-30", nil)
	c.want(400, "GET", p+"?date=03/02/2026", nil)
}

func TestRoomsSpecDeleteBooking(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "A", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	m := c.want(201, "POST", p, book("x", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
	bid := int(m["id"].(float64))
	code, _, body := c.do("DELETE", fmt.Sprintf("/bookings/%d", bid), nil)
	if code != 204 || len(bytes.TrimSpace(body)) != 0 {
		t.Fatalf("delete: %d %q", code, body)
	}
	c.want(404, "DELETE", fmt.Sprintf("/bookings/%d", bid), nil)
	c.want(201, "POST", p, book("again", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
}

func TestRoomsSpecAvailability(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "A", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	free := func(date string) string {
		code, _, b := c.do("GET", fmt.Sprintf("/rooms/%d/availability?date=%s", id, date), nil)
		if code != 200 {
			t.Fatalf("availability %s: %d %s", date, code, b)
		}
		var r struct {
			Date string
			Free []struct{ Start, End string }
		}
		if err := json.Unmarshal(b, &r); err != nil || r.Date != date {
			t.Fatalf("availability %s: %s", date, b)
		}
		s := []string{}
		for _, f := range r.Free {
			s = append(s, f.Start[11:16]+"-"+f.End[11:16])
		}
		return strings.Join(s, " ")
	}
	if got := free("2026-03-02"); got != "08:00-18:00" {
		t.Fatalf("empty day: %q", got)
	}
	c.want(201, "POST", p, book("a", "2026-03-02T07:00:00Z", "2026-03-02T09:00:00Z", 2))
	c.want(201, "POST", p, book("b", "2026-03-02T10:00:00Z", "2026-03-02T11:00:00Z", 2))
	c.want(201, "POST", p, book("c", "2026-03-02T11:00:00Z", "2026-03-02T12:30:00Z", 2))
	c.want(201, "POST", p, book("d", "2026-03-02T17:30:00Z", "2026-03-02T19:00:00Z", 2))
	if got := free("2026-03-02"); got != "09:00-10:00 12:30-17:30" {
		t.Fatalf("busy day: %q", got)
	}
	c.want(201, "POST", p, book("e", "2026-03-03T08:00:00Z", "2026-03-03T16:00:00Z", 2))
	c.want(201, "POST", p, book("f", "2026-03-03T16:00:00Z", "2026-03-03T18:00:00Z", 2))
	if got := free("2026-03-03"); got != "" {
		t.Fatalf("full day: %q", got)
	}
	c.want(400, "GET", fmt.Sprintf("/rooms/%d/availability", id), nil)
}

func TestRoomsSpecErrorFormatAndContentType(t *testing.T) {
	c := newClient(t, t.TempDir())
	for _, req := range []struct {
		method, path string
		body         any
		status       int
	}{
		{"POST", "/rooms", map[string]any{"name": "", "capacity": 2}, 400},
		{"GET", "/rooms/42", nil, 404},
		{"POST", "/rooms", map[string]any{"name": "A", "capacity": 2}, 201},
		{"POST", "/rooms", map[string]any{"name": "a", "capacity": 2}, 409},
		{"GET", "/rooms", nil, 200},
	} {
		code, h, b := c.do(req.method, req.path, req.body)
		if code != req.status || !strings.HasPrefix(h.Get("Content-Type"), "application/json") {
			t.Fatalf("%s %s: %d %q", req.method, req.path, code, h.Get("Content-Type"))
		}
		if code >= 400 {
			var e map[string]any
			if json.Unmarshal(b, &e) != nil || e["error"] == nil || e["error"] == "" {
				t.Fatalf("%s %s: error body %s", req.method, req.path, b)
			}
		}
	}
}

func TestRoomsSpecMethodNotAllowed405(t *testing.T) {
	c := newClient(t, t.TempDir())
	room(c, "A", 8)
	for _, mp := range [][2]string{{"PUT", "/rooms"}, {"DELETE", "/rooms/1"}, {"PATCH", "/rooms/1/bookings"}} {
		if code, _, _ := c.do(mp[0], mp[1], nil); code != 405 {
			t.Fatalf("%s %s: %d", mp[0], mp[1], code)
		}
	}
	if code, _, _ := c.do("GET", "/nothing/here", nil); code != 404 {
		t.Fatalf("unknown path: %d", code)
	}
}

func TestRoomsSpecIDsNotReused(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "A", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	c.want(201, "POST", p, book("1", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
	m := c.want(201, "POST", p, book("2", "2026-03-02T10:00:00Z", "2026-03-02T11:00:00Z", 2))
	c.want(204, "DELETE", fmt.Sprintf("/bookings/%v", m["id"]), nil)
	n := c.want(201, "POST", p, book("3", "2026-03-02T10:00:00Z", "2026-03-02T11:00:00Z", 2))
	if n["id"] != 3.0 {
		t.Fatalf("booking id after delete: %v", n["id"])
	}
	if r := room(c, "B", 2); r != 2 {
		t.Fatalf("room ids are their own counter: %d", r)
	}
}

func TestRoomsSpecPersistence(t *testing.T) {
	dir := t.TempDir() + "/nested/data"
	c := newClient(t, dir)
	id := room(c, "A", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	c.want(201, "POST", p, book("kept", "2026-03-02T09:00:00Z", "2026-03-02T10:00:00Z", 2))
	m := c.want(201, "POST", p, book("gone", "2026-03-02T10:00:00Z", "2026-03-02T11:00:00Z", 2))
	c.want(204, "DELETE", fmt.Sprintf("/bookings/%v", m["id"]), nil)

	d := newClient(t, dir)
	if l := d.list("/rooms"); len(l) != 1 || l[0]["name"] != "A" {
		t.Fatalf("rooms after reopen: %v", l)
	}
	if l := d.list(p); len(l) != 1 || l[0]["title"] != "kept" {
		t.Fatalf("bookings after reopen: %v", l)
	}
	d.want(409, "POST", p, book("clash", "2026-03-02T09:30:00Z", "2026-03-02T10:00:00Z", 2))
	n := d.want(201, "POST", p, book("next", "2026-03-02T12:00:00Z", "2026-03-02T13:00:00Z", 2))
	if n["id"] != 3.0 {
		t.Fatalf("booking counter after reopen: %v", n["id"])
	}
	if r := room(d, "B", 2); r != 2 {
		t.Fatalf("room counter after reopen: %d", r)
	}
}

func TestRoomsSpecConcurrentBookingsNoDoubleBooking(t *testing.T) {
	c := newClient(t, t.TempDir())
	id := room(c, "A", 8)
	p := fmt.Sprintf("/rooms/%d/bookings", id)
	var wg sync.WaitGroup
	var mu sync.Mutex
	codes := map[int]int{}
	for i := 0; i < 60; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			start := fmt.Sprintf("2026-03-02T%02d:%02d:00Z", 9+(i%4)/2, (i%2)*30)
			b, _ := json.Marshal(book(fmt.Sprint(i), start, "2026-03-02T11:00:00Z", 2))
			r := httptest.NewRequest("POST", p, bytes.NewReader(b))
			w := httptest.NewRecorder()
			c.h.ServeHTTP(w, r)
			mu.Lock()
			codes[w.Code]++
			mu.Unlock()
		}(i)
	}
	wg.Wait()
	if codes[201] != 1 || codes[409] != 59 {
		t.Fatalf("status counts %v, want one 201 and 59 409", codes)
	}
	if l := c.list(p); len(l) != 1 {
		t.Fatalf("bookings stored: %d", len(l))
	}
}
'''

SOLUTION = r'''package booking

import (
	"encoding/json"
	"errors"
	"net/http"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

type Room struct {
	ID       int    `json:"id"`
	Name     string `json:"name"`
	Capacity int    `json:"capacity"`
}

type Booking struct {
	ID     int       `json:"id"`
	RoomID int       `json:"room_id"`
	Title  string    `json:"title"`
	Start  time.Time `json:"start"`
	End    time.Time `json:"end"`
	Guests int       `json:"guests"`
}

type state struct {
	Rooms       []Room    `json:"rooms"`
	Bookings    []Booking `json:"bookings"`
	NextRoom    int       `json:"next_room"`
	NextBooking int       `json:"next_booking"`
}

type server struct {
	mu   sync.Mutex
	path string
	st   state
}

func NewHandler(dataDir string) (http.Handler, error) {
	if err := os.MkdirAll(dataDir, 0o755); err != nil {
		return nil, err
	}
	s := &server{path: filepath.Join(dataDir, "state.json"), st: state{NextRoom: 1, NextBooking: 1}}
	if b, err := os.ReadFile(s.path); err == nil {
		if err := json.Unmarshal(b, &s.st); err != nil {
			return nil, err
		}
	} else if !errors.Is(err, os.ErrNotExist) {
		return nil, err
	}
	m := http.NewServeMux()
	m.HandleFunc("POST /rooms", s.createRoom)
	m.HandleFunc("GET /rooms", s.listRooms)
	m.HandleFunc("GET /rooms/{id}", s.getRoom)
	m.HandleFunc("POST /rooms/{id}/bookings", s.createBooking)
	m.HandleFunc("GET /rooms/{id}/bookings", s.listBookings)
	m.HandleFunc("GET /rooms/{id}/availability", s.availability)
	m.HandleFunc("DELETE /bookings/{id}", s.deleteBooking)
	return m, nil
}

func (s *server) save() error {
	b, err := json.Marshal(s.st)
	if err != nil {
		return err
	}
	tmp := s.path + ".tmp"
	if err := os.WriteFile(tmp, b, 0o644); err != nil {
		return err
	}
	return os.Rename(tmp, s.path)
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func fail(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}

func (s *server) room(r *http.Request) (*Room, bool) {
	id, err := strconv.Atoi(r.PathValue("id"))
	if err != nil {
		return nil, false
	}
	for i := range s.st.Rooms {
		if s.st.Rooms[i].ID == id {
			return &s.st.Rooms[i], true
		}
	}
	return nil, false
}

func (s *server) createRoom(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Name     *string `json:"name"`
		Capacity int     `json:"capacity"`
	}
	if json.NewDecoder(r.Body).Decode(&in) != nil || in.Name == nil {
		fail(w, 400, "invalid body")
		return
	}
	name := strings.TrimSpace(*in.Name)
	if name == "" || len([]rune(name)) > 60 || in.Capacity < 1 || in.Capacity > 500 {
		fail(w, 400, "invalid room")
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, x := range s.st.Rooms {
		if strings.EqualFold(x.Name, name) {
			fail(w, 409, "a room with that name exists")
			return
		}
	}
	rm := Room{ID: s.st.NextRoom, Name: name, Capacity: in.Capacity}
	s.st.NextRoom++
	s.st.Rooms = append(s.st.Rooms, rm)
	if err := s.save(); err != nil {
		fail(w, 500, err.Error())
		return
	}
	writeJSON(w, 201, rm)
}

func (s *server) listRooms(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := append([]Room{}, s.st.Rooms...)
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	writeJSON(w, 200, out)
}

func (s *server) getRoom(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rm, ok := s.room(r)
	if !ok {
		fail(w, 404, "no such room")
		return
	}
	writeJSON(w, 200, rm)
}

func quarter(t time.Time) bool { return t.Second() == 0 && t.Nanosecond() == 0 && t.Minute()%15 == 0 }

func (s *server) createBooking(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rm, ok := s.room(r)
	if !ok {
		fail(w, 404, "no such room")
		return
	}
	var in struct {
		Title  string `json:"title"`
		Start  string `json:"start"`
		End    string `json:"end"`
		Guests int    `json:"guests"`
	}
	if json.NewDecoder(r.Body).Decode(&in) != nil {
		fail(w, 400, "invalid body")
		return
	}
	start, e1 := time.Parse(time.RFC3339, in.Start)
	end, e2 := time.Parse(time.RFC3339, in.End)
	start, end = start.UTC(), end.UTC()
	if strings.TrimSpace(in.Title) == "" || e1 != nil || e2 != nil || !quarter(start) || !quarter(end) || !end.After(start) ||
		end.Sub(start) > 8*time.Hour || in.Guests < 1 {
		fail(w, 400, "invalid booking")
		return
	}
	if in.Guests > rm.Capacity {
		fail(w, 422, "more guests than the room holds")
		return
	}
	for _, b := range s.st.Bookings {
		if b.RoomID == rm.ID && start.Before(b.End) && b.Start.Before(end) {
			fail(w, 409, "overlaps another booking")
			return
		}
	}
	b := Booking{ID: s.st.NextBooking, RoomID: rm.ID, Title: in.Title, Start: start, End: end, Guests: in.Guests}
	s.st.NextBooking++
	s.st.Bookings = append(s.st.Bookings, b)
	if err := s.save(); err != nil {
		fail(w, 500, err.Error())
		return
	}
	writeJSON(w, 201, b)
}

func day(r *http.Request, required bool) (time.Time, time.Time, bool, bool) {
	q := r.URL.Query().Get("date")
	if q == "" {
		return time.Time{}, time.Time{}, !required, false
	}
	d, err := time.Parse("2006-01-02", q)
	if err != nil {
		return time.Time{}, time.Time{}, false, false
	}
	return d, d.Add(24 * time.Hour), true, true
}

func (s *server) roomBookings(id int) []Booking {
	out := []Booking{}
	for _, b := range s.st.Bookings {
		if b.RoomID == id {
			out = append(out, b)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Start.Before(out[j].Start) })
	return out
}

func (s *server) listBookings(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rm, ok := s.room(r)
	if !ok {
		fail(w, 404, "no such room")
		return
	}
	from, to, valid, has := day(r, false)
	if !valid {
		fail(w, 400, "invalid date")
		return
	}
	out := []Booking{}
	for _, b := range s.roomBookings(rm.ID) {
		if !has || (b.Start.Before(to) && from.Before(b.End)) {
			out = append(out, b)
		}
	}
	writeJSON(w, 200, out)
}

func (s *server) availability(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	rm, ok := s.room(r)
	if !ok {
		fail(w, 404, "no such room")
		return
	}
	d, _, valid, has := day(r, true)
	if !valid || !has {
		fail(w, 400, "invalid date")
		return
	}
	cur, close := d.Add(8*time.Hour), d.Add(18*time.Hour)
	type iv struct {
		Start time.Time `json:"start"`
		End   time.Time `json:"end"`
	}
	free := []iv{}
	for _, b := range s.roomBookings(rm.ID) {
		if !b.End.After(cur) || !b.Start.Before(close) {
			continue
		}
		if b.Start.After(cur) {
			free = append(free, iv{cur, b.Start})
		}
		if b.End.After(cur) {
			cur = b.End
		}
	}
	if cur.Before(close) {
		free = append(free, iv{cur, close})
	}
	writeJSON(w, 200, map[string]any{"date": d.Format("2006-01-02"), "free": free})
}

func (s *server) deleteBooking(w http.ResponseWriter, r *http.Request) {
	s.mu.Lock()
	defer s.mu.Unlock()
	id, err := strconv.Atoi(r.PathValue("id"))
	for i, b := range s.st.Bookings {
		if err == nil && b.ID == id {
			s.st.Bookings = append(s.st.Bookings[:i], s.st.Bookings[i+1:]...)
			if err := s.save(); err != nil {
				fail(w, 500, err.Error())
				return
			}
			w.WriteHeader(204)
			return
		}
	}
	fail(w, 404, "no such booking")
}
'''


def build():
    return Task(
        name="build-go-booking", prompt=PROMPT,
        files={"go.mod": "module example.com/rooms\n\ngo 1.24\n", "SPEC.md": SPEC, "README.md": README},
        hidden={"booking/zz_hidden_acceptance_test.go": TESTS},
        # only the hidden tests count (as tasks/ run theirs by name): an agent's own tests in the package ran beside them
        # once (a committed booking_test.go, 19/19 for 17 hidden, 2026-12-12)
        hidden_cmd="go test -json -count=1 -run '^TestRoomsSpec' ./booking/ 2>&1",
        total=17,
        meta={"kind": "build", "domain": "backend", "lang": "go", "difficulty": "medium",
              "source": "written spec, hidden acceptance tests (17)"},
        solution={"booking/booking.go": SOLUTION})
