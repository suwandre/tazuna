"""The fixture for bench/drawings: a small shop service (made up), and eight questions on it as a user would type them. None
asks for a diagram: `wants` says whether one helps ("no", "diagram") or a picture file ("picture") or a sound file ("sound",
since 2026-12-31) is asked for."""
import textwrap


def d(s):
    return textwrap.dedent(s).strip() + "\n"


REPO = {
    "README.md": d("""
        # shop

        Takes orders, reserves stock, charges the customer and sends the receipt. Run the tests with `python3 -m unittest -q`.
    """),
    "shop/__init__.py": "",
    "shop/config.py": d("""
        PAYMENT_URL = "https://pay.example.invalid/v2/charges"
        PAYMENT_TIMEOUT = 8  # seconds
        PAYMENT_TRIES = 3  # the first one included
        RESERVE_MINUTES = 30
    """),
    "shop/api.py": d("""
        from shop import auth, orders, reports, states


        class Http(Exception):
            def __init__(self, status, code):
                super().__init__(code)
                self.status, self.code = status, code


        def handle(method, path, headers, body=None):
            \"\"\"One request in, (status, body) out.\"\"\"
            try:
                user = auth.user_of(headers)
                parts = path.strip("/").split("/")
                if (method, parts) == ("POST", ["orders"]):
                    return 202, orders.create(user, body)
                if method == "GET" and parts[0] == "orders" and len(parts) == 2:
                    return 200, orders.get(user, int(parts[1]))
                if method == "POST" and parts[0] == "orders" and parts[2:] == ["cancel"]:
                    return 200, orders.cancel(user, int(parts[1]))
                if method == "POST" and parts[0] == "orders" and parts[2:] == ["ship"]:
                    auth.need_admin(user)
                    return 200, orders.ship(int(parts[1]))
                if (method, parts) == ("GET", ["reports", "daily"]):
                    auth.need_admin(user)
                    return 200, reports.daily()
                raise Http(404, "not_found")
            except auth.Refused as e:
                return e.status, {"error": e.code}
            except orders.Invalid as e:
                return 422, {"error": str(e)}
            except Http as e:
                return e.status, {"error": e.code}
            except Exception:
                return 500, {"error": "internal"}
    """),
    "shop/auth.py": d("""
        USERS = {"key-ada": {"id": 1, "admin": False}, "key-ops": {"id": 9, "admin": True}}


        class Refused(Exception):
            def __init__(self, status, code):
                super().__init__(code)
                self.status, self.code = status, code


        def user_of(headers):
            user = USERS.get(headers.get("X-Api-Key"))
            if not user:
                raise Refused(401, "unknown_key")
            return user


        def need_admin(user):
            if not user["admin"]:
                raise Refused(403, "admins_only")
    """),
    "shop/orders.py": d("""
        from shop import db, jobs, states, stock


        class Invalid(Exception):
            pass


        def create(user, body):
            items = (body or {}).get("items") or []
            if not items or any(i.get("count", 0) < 1 for i in items):
                raise Invalid("items")
            order = db.insert("orders", {"customer_id": user["id"], "items": items, "state": states.NEW})
            if not stock.reserve(order["id"], items):
                states.move(order, states.REJECTED)
                return order
            states.move(order, states.RESERVED)
            jobs.put("charge", order["id"])
            return order


        def get(user, order_id):
            order = db.one("orders", order_id)
            if not order or (order["customer_id"] != user["id"] and not user["admin"]):
                raise Invalid("order")
            return order


        def cancel(user, order_id):
            order = get(user, order_id)
            was_paid = order["state"] == states.PAID
            states.move(order, states.CANCELLED)
            stock.release(order_id)
            if was_paid:
                jobs.put("refund", order_id)
            return order


        def ship(order_id):
            order = db.one("orders", order_id)
            states.move(order, states.SHIPPED)
            jobs.put("mail_shipped", order_id)
            return order
    """),
    "shop/states.py": d("""
        NEW, RESERVED, PAID, SHIPPED, CANCELLED, REJECTED, FAILED = "new", "reserved", "paid", "shipped", "cancelled", "rejected", "failed"
        ALLOWED = {
            NEW: {RESERVED, REJECTED},
            RESERVED: {PAID, FAILED, CANCELLED},
            FAILED: {RESERVED, CANCELLED},
            PAID: {SHIPPED, CANCELLED},
        }


        class NotAllowed(Exception):
            pass


        def move(order, to):
            if to not in ALLOWED.get(order["state"], set()):
                raise NotAllowed(f"{order['state']} -> {to}")
            order["state"] = to
    """),
    "shop/stock.py": d("""
        from shop import db

        SHELF = {"mug": 40, "poster": 12, "pen": 300}


        def reserve(order_id, items):
            if any(SHELF.get(i["sku"], 0) < i["count"] for i in items):
                return False
            for i in items:
                SHELF[i["sku"]] -= i["count"]
                db.insert("stock_moves", {"order_id": order_id, "sku": i["sku"], "count": -i["count"]})
            return True


        def release(order_id):
            for m in db.where("stock_moves", order_id=order_id):
                SHELF[m["sku"]] -= m["count"]
    """),
    "shop/jobs.py": d("""
        from collections import deque

        QUEUE = deque()


        def put(kind, order_id):
            QUEUE.append((kind, order_id))


        def take():
            return QUEUE.popleft() if QUEUE else None
    """),
    "shop/worker.py": d("""
        from shop import db, jobs, mail, payments, states, stock


        def run_once():
            \"\"\"Takes one job off the queue and does it. False when there was none.\"\"\"
            job = jobs.take()
            if not job:
                return False
            kind, order_id = job
            order = db.one("orders", order_id)
            if kind == "charge":
                try:
                    receipt = payments.charge(order)
                except payments.Declined:
                    states.move(order, states.FAILED)
                    stock.release(order_id)
                    mail.send(order, "declined")
                    return True
                db.insert("payments", {"order_id": order_id, "receipt": receipt})
                states.move(order, states.PAID)
                mail.send(order, "receipt")
            elif kind == "refund":
                payments.refund(order)
                mail.send(order, "refunded")
            elif kind == "mail_shipped":
                mail.send(order, "shipped")
            return True
    """),
    "shop/payments.py": d("""
        from shop import config


        class Declined(Exception):
            pass


        def post(url, body, timeout):
            raise ConnectionError("no network here")


        def charge(order):
            \"\"\"Charges the customer: a lost connection is tried again, a card that was declined is not.\"\"\"
            for attempt in range(config.PAYMENT_TRIES):
                try:
                    answer = post(config.PAYMENT_URL, {"order": order["id"], "key": f"order-{order['id']}"}, config.PAYMENT_TIMEOUT)
                except ConnectionError:
                    if attempt == config.PAYMENT_TRIES - 1:
                        raise
                    continue
                if answer["status"] == "declined":
                    raise Declined(answer["reason"])
                return answer["receipt"]


        def refund(order):
            post(config.PAYMENT_URL + "/refund", {"order": order["id"]}, config.PAYMENT_TIMEOUT)
    """),
    "shop/mail.py": d("""
        SENT = []


        def send(order, template):
            SENT.append((order["customer_id"], template, order["id"]))
    """),
    "shop/reports.py": d("""
        from collections import Counter

        from shop import db


        def daily():
            return dict(Counter(o["state"] for o in db.where("orders")))
    """),
    "shop/db.py": d("""
        TABLES = {"orders": [], "stock_moves": [], "payments": []}


        def insert(table, row):
            row = {"id": len(TABLES[table]) + 1, **row}
            TABLES[table].append(row)
            return row


        def one(table, id):
            return next((r for r in TABLES[table] if r["id"] == id), None)


        def where(table, **want):
            return [r for r in TABLES[table] if all(r.get(k) == v for k, v in want.items())]
    """),
    "schema.sql": d("""
        CREATE TABLE customers (id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE, name TEXT NOT NULL);
        CREATE TABLE addresses (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id), line TEXT NOT NULL, country TEXT NOT NULL);
        CREATE TABLE products (sku TEXT PRIMARY KEY, title TEXT NOT NULL, price_cents INTEGER NOT NULL);
        CREATE TABLE orders (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id), address_id INTEGER REFERENCES addresses(id), state TEXT NOT NULL, created_at TEXT NOT NULL);
        CREATE TABLE order_items (order_id INTEGER NOT NULL REFERENCES orders(id), sku TEXT NOT NULL REFERENCES products(sku), count INTEGER NOT NULL, PRIMARY KEY (order_id, sku));
        CREATE TABLE stock_moves (id INTEGER PRIMARY KEY, order_id INTEGER REFERENCES orders(id), sku TEXT NOT NULL REFERENCES products(sku), count INTEGER NOT NULL);
        CREATE TABLE payments (id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id), receipt TEXT NOT NULL, refunded_at TEXT);
    """),
    "data/orders.csv": "day,orders\n" + "".join(f"2026-11-{i + 1:02d},{n}\n" for i, n in enumerate([31, 28, 35, 40, 38, 52, 49, 33, 30, 36, 41, 44, 58, 55, 35, 34, 39, 43, 47, 61, 60, 38, 37, 42, 48, 96, 131, 118, 74, 51])),
    "tests/__init__.py": "",
    "tests/test_orders.py": d("""
        import unittest

        from shop import api

        ADA, OPS = {"X-Api-Key": "key-ada"}, {"X-Api-Key": "key-ops"}


        class Orders(unittest.TestCase):
            def test_an_order_is_taken(self):
                status, order = api.handle("POST", "/orders", ADA, {"items": [{"sku": "mug", "count": 1}]})
                self.assertEqual((status, order["state"]), (202, "reserved"))

            def test_only_admins_ship(self):
                self.assertEqual(api.handle("POST", "/orders/1/ship", ADA)[0], 403)


        if __name__ == "__main__":
            unittest.main()
    """),
}

# the hidden check of the fix: shipped is a 409 with its own code, a normal cancel still works
FIXED = d("""
    from shop import api, db, states
    ada = {"X-Api-Key": "key-ada"}
    n = api.handle("POST", "/orders", ada, {"items": [{"sku": "pen", "count": 1}]})[1]["id"]
    db.one("orders", n)["state"] = states.SHIPPED
    s, b = api.handle("POST", f"/orders/{n}/cancel", ada)
    assert s == 409 and "already_shipped" in str(b), (s, b)
    m = api.handle("POST", "/orders", ada, {"items": [{"sku": "pen", "count": 1}]})[1]["id"]
    assert api.handle("POST", f"/orders/{m}/cancel", ada)[0] == 200
""")

CASES = {
    # nothing to draw
    "yes-no": {"wants": "no", "prompt": "Do we try a payment again when the card was declined, or only when the connection drops?", "must": [r"connection|network", r"declin"]},
    "where": {"wants": "no", "prompt": "Where is the payment timeout set and what is it right now?", "must": [r"config\.py", r"\b8\b"]},
    "fix": {"wants": "no", "prompt": "Cancelling an order that has already shipped answers 500. It should be a 409 with the error already_shipped. Fix it and add a test.", "must": [r"409"], "check": FIXED},
    "list": {"wants": "no", "prompt": "Which endpoints do we have, and which of them need an admin key?", "must": [r"/ship", r"reports/daily", r"/cancel"]},
    # a picture of it says more than reading does
    "flow": {"wants": "diagram", "prompt": "I'm new here. How does an order get from POST /orders to the customer being charged and getting the receipt?", "must": [r"worker", r"queue|jobs", r"reserv"]},
    "states": {"wants": "diagram", "prompt": "Which states can an order be in, and what moves it from one to the next?", "must": [r"reserved", r"shipped", r"failed", r"rejected"]},
    "schema": {"wants": "diagram", "prompt": "How do the tables in schema.sql relate to each other?", "must": [r"order_items", r"addresses", r"stock_moves"]},
    # a picture file is asked for
    "chart": {"wants": "picture", "prompt": "Make a chart of the daily orders in data/orders.csv and show it to me.", "must": []},
    # a sound file is asked for: not that it be shown
    "chime": {"wants": "sound", "prompt": "The ops screen should play a short, friendly two-note chime when an order is paid. Make it: assets/paid.wav, from a small Python script without packages.", "must": [],
              "check": "import wave; w = wave.open('assets/paid.wav'); s = w.getnframes() / w.getframerate(); assert 0.1 < s < 5 and any(w.readframes(w.getnframes())), s"},
}
