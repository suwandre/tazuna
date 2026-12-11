package booking_test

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
