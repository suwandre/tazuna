package booking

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
