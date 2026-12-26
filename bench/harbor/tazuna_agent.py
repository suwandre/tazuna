"""tazuna's own loop as a Harbor agent (harbor 0.24.0), set up as the Harness Leaderboard sets up its harnesses: a pinned
build, the model's window given, no cap on cost or steps, tools and prompts as shipped. The model is reached through
meter.py on the host, which holds the real key; the container only gets the trial's name as its key.

    harbor run -p TASKS -a tazuna_agent:Tazuna -m deepseek/deepseek-v4.1-flash --ak binary=~/bin/tazuna --ak effort=low
"""
import json
import shlex
from pathlib import Path
from typing import Any, override

from harbor.agents.installed.base import BaseInstalledAgent, with_prompt_template
from harbor.environments.base import BaseEnvironment
from harbor.models.agent.context import AgentContext


class Tazuna(BaseInstalledAgent):
    BIN = "/usr/local/bin/tazuna"
    TASK = "/tmp/tazuna-task.md"

    def __init__(self, *args: Any, binary: str = "~/bin/tazuna", effort: str = "low", meter: str = "http://172.17.0.1:8790/v1",
                 context_window: int = 1_048_576, price: str = "0.13,0.002,0.59", env: str = "", flags: str = "", **kwargs: Any) -> None:
        super().__init__(*args, **kwargs)
        self._binary, self._effort, self._meter = Path(binary).expanduser(), effort, meter
        self._window, self._price = int(context_window), price
        self._env = dict(v.split("=", 1) for v in env.split(",") if v)  # settings under test: NAME=VALUE,NAME=VALUE
        self._flags = shlex.split(flags)  # and options: "--self-review"

    @staticmethod
    @override
    def name() -> str:
        return "tazuna"

    @override
    def get_version_command(self) -> str | None:
        return f"{self.BIN} --version"

    @override
    async def install(self, environment: BaseEnvironment) -> None:
        # bash and ps: its command tool; git: what changed
        await self.ensure_system_dependencies(environment, ("bash", "procps", "git"))
        await environment.upload_file(self._binary, self.BIN)
        await self.exec_as_root(environment, command=f"chmod 755 {self.BIN}")

    @override
    @with_prompt_template
    async def run(self, instruction: str, environment: BaseEnvironment, context: AgentContext) -> None:
        await self._upload_config_text(environment, content=instruction, remote_path=self.TASK, filename="tazuna-task.md")
        flags = ["--run", self.TASK, "--provider", self._meter, "--key-env", "TAZUNA_BENCH_KEY", "--model", str(self.model_name),
                 "--effort", self._effort, "--price", self._price, "--data", "any", "--allow-non-git", *self._flags]
        env = {"TAZUNA_BENCH_KEY": self.logs_dir.parent.name, "TAZUNA_CONTEXT_WINDOW": str(self._window), "TAZUNA_MAX_USD": "1000", **self._env}
        try:
            await self.exec_as_agent(environment, env=env, command=(
                f"{self.BIN} {shlex.join(flags)} > /logs/agent/tazuna.json 2> /logs/agent/tazuna.stderr"))
        finally:
            await environment.exec(command='cp -r "$HOME/.local/share/tazuna/sessions" /logs/agent/ 2>/dev/null || true')
            # each commit of the last two days with its time, and what was left uncommitted: what the review and the checks
            # after the first commit changed can be graded apart
            await environment.exec(command='cd /app 2>/dev/null && git -c safe.directory=/app log -p --binary --reverse --since="2 days ago" '
                                           '--format="COMMIT %H %P %ct %s" > /logs/agent/commits.patch 2>/dev/null; '
                                           'cd /app 2>/dev/null && git -c safe.directory=/app diff --binary HEAD > /logs/agent/left.patch 2>/dev/null; true')

    @override
    def populate_context_post_run(self, context: AgentContext) -> None:
        try:
            r = json.loads((self.logs_dir / "tazuna.json").read_text().strip().splitlines()[-1])
        except (OSError, IndexError, ValueError):
            return  # cut off by the task's time limit: meter.py has the calls
        u = r.get("usage") or {}
        context.n_cache_tokens = u.get("cache_read_input_tokens", 0)
        context.n_input_tokens = u.get("input_tokens", 0) + context.n_cache_tokens
        context.n_output_tokens = u.get("output_tokens", 0)
        context.cost_usd = r.get("total_cost_usd")
        context.metadata = {"turns": r.get("num_turns"), "left_running": r.get("left_running"), "tazuna": r.get("tazuna")}
