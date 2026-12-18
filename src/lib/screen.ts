/** What the main area shows: the server browser, one open connection's tab, or the backups. */
export type Screen = { kind: "servers" } | { kind: "tab"; sessionId: string } | { kind: "backups" };

export const SERVERS: Screen = { kind: "servers" };
export const BACKUPS: Screen = { kind: "backups" };
