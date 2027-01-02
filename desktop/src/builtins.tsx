// tazuna's own parts, registered in the window's spots the same way a plugin registers (docs/PLUGINS.md): a plugin can
// replace any of them by registering its id, or hide it. Imported once by main.tsx.
// EffortPill (a pill of its own until desktop 0.1.70) stays exported for a plugin that wants it back
import { AutomationsButton } from "./components/Automations";
import { MicButton } from "./components/Dictate";
import { AttachButton, LaterButton, ModelPill, ModePill, SellerPill, WherePill } from "./components/Composer";
import { ChangesSection, ChecksSection, PrSection, Timeline } from "./components/Rail";
import { PlanSection } from "./components/Plan";
import { StatsSection } from "./components/Stats";
import { NewChatButton, OpenFolderButton, SettingsRow } from "./components/Sidebar";
import { Step } from "./components/Step";
import { MessageChange, MessageFailure, MessageImages, MessageMeta, MessageSounds, UserMessage } from "./components/Transcript";
import { Suspense } from "react";
import { Markdown } from "./lib/markdown";
import { slots } from "./lib/slots";
import { SubPart } from "./lib/subs";
import type { Message, ToolStep } from "./lib/types";

const own = "tazuna";


// what changed and its checks first, the numbers under them: the panel is opened to see the work (design review 16, the
// user's go-ahead; the numbers led from 2026-11-25, mockups/v11.html)
slots.register({ id: "rail.plan", slot: "rail", order: 3, source: own, render: PlanSection });
slots.register({ id: "rail.changes", slot: "rail", order: 5, source: own, render: ChangesSection });
slots.register({ id: "rail.checks", slot: "rail", order: 8, source: own, render: ChecksSection });
slots.register({ id: "rail.stats", slot: "rail", order: 10, source: own, render: StatsSection });
slots.register({ id: "rail.pr", slot: "rail", order: 30, source: own, render: PrSection });

slots.register({ id: "rail.timeline", slot: "rail", order: 50, source: own, render: Timeline });

slots.register({ id: "composer.where", slot: "composer.pills", order: 5, source: own, render: WherePill });
slots.register({ id: "composer.mode", slot: "composer.pills", order: 10, source: own, render: ModePill });
slots.register({ id: "composer.model", slot: "composer.pills", order: 20, source: own, render: ModelPill });
slots.register({ id: "composer.seller", slot: "composer.pills", order: 25, source: own, render: SellerPill });
slots.register({ id: "composer.attach", slot: "composer.pills", order: 40, source: own, render: AttachButton });
slots.register({ id: "composer.speak", slot: "composer.pills", order: 42, source: own, render: MicButton });
slots.register({ id: "composer.later", slot: "composer.pills", order: 45, source: own, render: LaterButton });

slots.register({ id: "sidebar.new-chat", slot: "sidebar.top", order: 10, source: own, render: NewChatButton });
slots.register({ id: "sidebar.open-folder", slot: "sidebar.top", order: 20, source: own, render: OpenFolderButton });
slots.register({ id: "sidebar.automations", slot: "sidebar.top", order: 30, source: own, render: AutomationsButton });
slots.register({ id: "sidebar.settings", slot: "sidebar.footer", order: 10, source: own, render: SettingsRow });

slots.register({ id: "message.user.default", slot: "message.user", order: 10, source: own, render: UserMessage });
slots.register({ id: "message.text.markdown", slot: "message.text", order: 10, source: own, render: ({ text, live }: { text: string; live?: boolean }) => <Markdown text={text} live={live} /> });
slots.register({ id: "message.failure", slot: "message.after", order: 5, source: own, render: MessageFailure });
slots.register({ id: "message.images", slot: "message.after", order: 8, source: own, render: MessageImages });
slots.register({ id: "message.sounds", slot: "message.after", order: 8, source: own, render: MessageSounds });
slots.register({ id: "message.change", slot: "message.after", order: 10, source: own, render: MessageChange });
slots.register({ id: "message.subagents", slot: "message.after", order: 15, source: own,
  render: ({ message }: { message: Message }) => (message.role === "agent" && message.subs?.length ? <Suspense fallback={null}><SubPart part="SubCard" message={message} /></Suspense> : null) });
slots.register({ id: "message.meta", slot: "message.after", order: 20, source: own, render: MessageMeta });
slots.register({ id: "tool.view.default", slot: "tool.view", order: 10, source: own,
  render: ({ step, solo }: { step: ToolStep; solo?: boolean }) => (step.sub ? <Suspense fallback={<Step t={step} />}><SubPart part="SubStep" t={step} /></Suspense> : <Step t={step} solo={solo} />) });
