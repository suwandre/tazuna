"""pi as the control beside tazuna (harbor 0.24.0): its score on the Harness Leaderboard is known, so on another route for the
same model it shows whether that route's model scores like the board's. Set up as the board's adapter does: installed from the
board's lock (--ak lock=DIR with package.json and package-lock.json), the model's limits given, GLM's compat flags, "--" before
the task, the event stream to a file only. The key in the container is the trial's name (meter.py)."""
import shlex
from pathlib import Path
from typing import Any, override

from harbor.agents.installed.node_install import nvm_node_install_snippet
from harbor.agents.installed.pi import Pi, PiOptions
from harbor.environments.base import BaseEnvironment
from pydantic import Field

LOCK = "/tmp/pi-lock"


class ControlPiOptions(PiOptions):
    lock: str = Field(default="~/pilock", description="Folder with the board's package.json and package-lock.json for pi.")
    meter: str = Field(default="http://172.17.0.1:8790/v1", description="Where meter.py answers.")
    context_window: int = 1_000_000
    max_output: int = 131_072


class ControlPi(Pi):
    options_model = ControlPiOptions
    options: ControlPiOptions

    @override
    async def install(self, environment: BaseEnvironment) -> None:
        for name in ("package.json", "package-lock.json"):
            await self._upload_config_text(environment, content=(Path(self.options.lock).expanduser() / name).read_text(), remote_path=f"{LOCK}/{name}", filename=name)
        await self.ensure_system_dependencies(environment, ("curl",))
        await self.exec_as_agent(environment, command=(
            f'set -euo pipefail; {nvm_node_install_snippet()} && mkdir -p "$HOME/.pi-lock" && cp {LOCK}/*.json "$HOME/.pi-lock/" && '
            'cd "$HOME/.pi-lock" && npm ci --ignore-scripts --no-audit --no-fund && '
            'ln -sf "$HOME/.pi-lock/node_modules/.bin/pi" "$(dirname "$(command -v node)")/pi" && pi --version'))

    @override
    def build_cli_flags(self) -> str:
        return f"{super().build_cli_flags()} --".lstrip()

    @override
    def _build_custom_models_json(self, access: Any, model_id: str) -> dict[str, Any]:
        model = {"id": model_id, "reasoning": True, "input": ["text", "image"], "contextWindow": self.options.context_window, "maxTokens": self.options.max_output,
                 "compat": {"supportsDeveloperRole": False, "supportsReasoningEffort": True}}
        return {"providers": {"harbor-endpoint": {"baseUrl": self.options.meter, "apiKey": self.logs_dir.parent.name, "api": "openai-completions", "models": [model]}}}

    @override
    async def exec_as_agent(self, environment: BaseEnvironment, command: str, **kwargs: Any) -> Any:
        out = shlex.quote(str(self.environment_logs_dir / self._OUTPUT_FILENAME))
        return await super().exec_as_agent(environment, command.replace(f"| stdbuf -oL tee {out}", f"> {out}"), **kwargs)
