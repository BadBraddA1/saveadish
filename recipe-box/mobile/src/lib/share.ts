import type { ShareIntent } from "expo-share-intent";

import { extractFirstUrl, looksLikeUrl, parseConnectionInput } from "./invite";
import type { PendingImport } from "./types";

export type SharedPayload =
  | { type: "invite"; raw: string }
  | { type: "import"; pending: PendingImport }
  | { type: "empty" };

export function readShareIntent(intent: ShareIntent): SharedPayload {
  const image = intent.files?.find((file) => (file.mimeType || "").startsWith("image/"));
  if (image?.path) {
    return {
      type: "import",
      pending: {
        kind: "photo",
        uri: image.path,
        name: image.fileName || "recipe.jpg",
        mimeType: image.mimeType || "image/jpeg",
      },
    };
  }

  const text = (intent.webUrl || intent.text || "").trim();
  if (!text) return { type: "empty" };

  const connection = parseConnectionInput(text);
  if (connection?.inviteToken) {
    return { type: "invite", raw: text };
  }

  const url = intent.webUrl || extractFirstUrl(text);
  if (url) {
    return { type: "import", pending: { kind: "url", url } };
  }
  if (looksLikeUrl(text)) {
    return { type: "import", pending: { kind: "url", url: text } };
  }
  return { type: "import", pending: { kind: "text", text } };
}
