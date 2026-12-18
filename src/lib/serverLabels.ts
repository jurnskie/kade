import type { ServerProfile } from "./api";
import { t } from "./i18n.svelte";

/** Short sign-in description of a saved connection, for the cards in the server browser. */
export function authChipOf(s: ServerProfile): string {
  const a = s.auth;
  switch (a.method) {
    case "one_password":
      return t("1Password SSH agent");
    case "agent":
      return "ssh-agent";
    case "key_file":
      return `${t("Key file")} ${a.path.split("/").pop() ?? ""}`.trim();
    case "password":
      return t("Password");
    case "one_password_secret":
      return t("Password from 1Password");
  }
}
