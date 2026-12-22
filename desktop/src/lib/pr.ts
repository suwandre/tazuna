// A pull request as the core's {"op": "pr"} returns it (gh pr view, plus the inline review comments).
export type Pr = {
  none?: boolean; error?: string; branch?: string;
  /** what is here is the last answer: asking again failed with this */
  stale?: string;
  number?: number; title?: string; state: string; url?: string; isDraft?: boolean; headRefName?: string; baseRefName?: string; reviewDecision?: string;
  statusCheckRollup?: { __typename?: string; name?: string; context?: string; status?: string; conclusion?: string; state?: string; detailsUrl?: string; targetUrl?: string }[];
  reviews?: { author?: { login: string }; authorAssociation?: string; state: string; body: string }[];
  comments?: { author?: { login: string }; authorAssociation?: string; body: string }[];
  inline?: { author?: string; association?: string; path: string; line?: number; body: string }[];
};

/** People with write access to the repository: only their comments go to the agent (anyone can comment on a public PR,
 * and a comment could carry instructions; security review). */
export const fromCollaborator = (association?: string) => ["OWNER", "MEMBER", "COLLABORATOR"].includes((association ?? "").toUpperCase());

/** A name from GitHub put in a message: one line, short. */
export const oneLine = (s: string, n = 80) => s.replace(/[\r\n]+/g, " ").slice(0, n);

export type Check = { name: string; state: "passed" | "failed" | "cancelled" | "running" | "skipped"; url?: string };

/** What is shown once GitHub was asked again: a failed ask keeps the last answer for the same branch, and says so (the whole
 * section went on a train without a network). */
export const kept = (was: Pr | undefined, now: Pr): Pr => (now.error && was?.number && (!now.branch || now.branch === was.headRefName) ? { ...was, stale: now.error } : now);

/** What needs you first: failed, cancelled, still running, then the passed and the skipped. */
const ORDER: Check["state"][] = ["failed", "cancelled", "running", "passed", "skipped"];
export const byNeed = (cs: Check[]) => ORDER.flatMap((s) => cs.filter((c) => c.state === s));

/** The checks in a few words, the worst first: "2 failed", "1 cancelled", "3 running", "checks passed". */
export function checksSaid(cs: Check[]): { text: string; tone: "bad" | "ok" | "" } | null {
  const n = (s: Check["state"]) => cs.filter((c) => c.state === s).length;
  return !cs.length ? null : n("failed") ? { text: `${n("failed")} failed`, tone: "bad" } : n("cancelled") ? { text: `${n("cancelled")} cancelled`, tone: "" }
    : n("running") ? { text: `${n("running")} running`, tone: "" } : { text: "checks passed", tone: "ok" };
}

/** gh's check runs and status contexts, each as passed, failed, cancelled (or gone stale), running or skipped. */
export function checksOf(pr: Pr): Check[] {
  return (pr.statusCheckRollup ?? []).map((c) => {
    const verdict = (c.conclusion || c.state || "").toUpperCase();
    const state: Check["state"] = ["SUCCESS", "NEUTRAL"].includes(verdict) ? "passed"
      : ["FAILURE", "ERROR", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE"].includes(verdict) ? "failed"
      : ["CANCELLED", "STALE"].includes(verdict) ? "cancelled"
      : verdict === "SKIPPED" ? "skipped" : "running";
    return { name: c.name || c.context || "check", state, url: c.detailsUrl || c.targetUrl };
  });
}

/** What "Ask tazuna to open one" sends (the PR panel and the work panel). */
export const OPEN_PR = "Commit what is ready, push this branch and open a pull request with gh pr create: a short title, and a description of what changed and why.";

/** The header chip's text: "#12 ✓", "#12 ✗ 2", "#12 …", "#12 merged". */
export function prChip(pr: Pr): string | null {
  if (pr.none || pr.error || !pr.number) return null;
  if (pr.state === "MERGED") return `#${pr.number} merged`;
  if (pr.state === "CLOSED") return `#${pr.number} closed`;
  const cs = checksOf(pr), failed = cs.filter((c) => c.state === "failed").length;
  return `PR #${pr.number}${failed ? ` ✗ ${failed}` : cs.some((c) => c.state === "running") ? " …" : cs.some((c) => c.state === "cancelled") ? "" : cs.length ? " ✓" : ""}`;
}

/** The check: bundled with esbuild, then `demo()`. */
export function demo() {
  const c = (name: string, conclusion: string, status = "COMPLETED") => ({ name, conclusion, status });
  const pr: Pr = { state: "OPEN", number: 7, headRefName: "fix/x", statusCheckRollup: [c("a", "SUCCESS"), c("b", "CANCELLED"), c("c", "", "IN_PROGRESS"), c("d", "FAILURE"), c("e", "SKIPPED"), c("f", "STALE"), c("g", "NEUTRAL")] };
  const cs = checksOf(pr), said = (l: Check[]) => { const s = checksSaid(l); return s ? `${s.text}/${s.tone}` : "none"; }, less = (...no: string[]) => cs.filter((x) => !no.includes(x.state));
  const cases: [string, string, string][] = [
    ["what needs you first, else as GitHub has them", byNeed(cs).map((x) => x.name).join(""), "dbfcage"],
    ["said by the worst", [cs, less("failed"), less("failed", "cancelled"), less("failed", "cancelled", "running"), []].map(said).join(), "1 failed/bad,2 cancelled/,1 running/,checks passed/ok,none"],
    ["a cancelled check is no tick on the chip", prChip({ ...pr, statusCheckRollup: [c("a", "SUCCESS"), c("b", "CANCELLED")] })!, "PR #7"],
    ["a failed ask keeps the last answer", JSON.stringify([kept(pr, { state: "", error: "no network" }).stale, kept(pr, { state: "", error: "x", branch: "fix/x" }).number]), '["no network",7]'],
    ["not another branch's", String(kept(pr, { state: "", error: "x", branch: "main" }).number), "undefined"],
    ["nor over an answer", String(kept({ ...pr, stale: "x" }, pr).stale), "undefined"],
    ["nothing known yet: the error", String(kept(undefined, { state: "", error: "x" }).error), "x"],
  ];
  const bad = cases.filter(([, got, want]) => got !== want).map(([what, got, want]) => `${what}: ${got} (wanted ${want})`);
  if (bad.length) throw new Error(bad.join("\n"));
  console.log("pr ok");
}
