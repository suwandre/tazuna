// In place of the window's lib/tazuna.ts: a phone has no core of its own beside it (vite.config.ts).
export const inTauri = false;
export const core = { openLink: (url: string) => void window.open(url, "_blank", "noopener") };
