// Every number (tazuna.fyi/numbers/): all that was measured, in the drawings of figures.ts.
import { bill, couples, memory, table, tests } from "../figures.ts";
import { comes } from "../shared.ts";

const on = new URLSearchParams(location.search).get("on"); // (a link about one system's figure opens with that system)
bill(); couples(); tests(); memory(on && ["macOS", "Windows", "Linux"].includes(on) ? on : undefined); table();
comes(".top > *, .sum, .too > *, .pair, .cost .fine, .tests .fine, .from h2, .notes");
