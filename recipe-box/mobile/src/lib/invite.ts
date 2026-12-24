import type { ConnectionHint } from "./types";

const APP_SCHEME = "familyrecipes";

export function normalizeServer(input: string): string {
  let value = input.trim();
  if (!value) return "";
  if (!/^https?:\/\//i.test(value)) {
    value = `https://${value}`;
  }
  try {
    const url = new URL(value);
    if (!url.host) return "";
    return `${url.protocol}//${url.host}`;
  } catch {
    return "";
  }
}

export function extractFirstUrl(text: string): string | null {
  const match = text.match(/https?:\/\/[^\s]+/i);
  if (!match) return null;
  return match[0].replace(/[),.;]+$/g, "");
}

function inviteTokenFromPath(pathname: string): string | undefined {
  const match = pathname.match(/\/invite\/([^/]+)/i);
  return match?.[1] ? decodeURIComponent(match[1]) : undefined;
}

function parseAppScheme(raw: string): ConnectionHint | null {
  try {
    const url = new URL(raw);
    if (url.protocol.replace(":", "").toLowerCase() !== APP_SCHEME) {
      return null;
    }
    const serverParam = url.searchParams.get("server") || url.searchParams.get("url") || "";
    const host = (url.hostname || "").toLowerCase();
    const parts = url.pathname.replace(/^\/+/, "").split("/").filter(Boolean);
    let inviteToken: string | undefined;
    if (host === "invite") {
      inviteToken = parts[0] || url.searchParams.get("token") || undefined;
    } else if (parts[0] === "invite") {
      inviteToken = parts[1];
    } else {
      inviteToken = url.searchParams.get("token") || undefined;
    }
    const server = normalizeServer(serverParam);
    if (!server && !inviteToken) return null;
    return { server, inviteToken };
  } catch {
    return null;
  }
}

export function parseConnectionInput(raw: string): ConnectionHint | null {
  const text = raw.trim();
  if (!text) return null;

  if (text.toLowerCase().startsWith(`${APP_SCHEME}:`)) {
    return parseAppScheme(text);
  }

  const candidate = extractFirstUrl(text) || text;
  const withScheme = /^https?:\/\//i.test(candidate) ? candidate : `https://${candidate}`;
  try {
    const url = new URL(withScheme);
    if (!url.host || url.host.includes(" ")) return null;
    const server = normalizeServer(`${url.protocol}//${url.host}`);
    if (!server) return null;
    return {
      server,
      inviteToken: inviteTokenFromPath(url.pathname),
    };
  } catch {
    return null;
  }
}

export function looksLikeUrl(text: string): boolean {
  const value = text.trim();
  return /^https?:\/\//i.test(value) || /^[\w.-]+\.[a-z]{2,}([/:].*)?$/i.test(value);
}

export function firstParam(value: string | string[] | undefined): string {
  if (Array.isArray(value)) return value[0] || "";
  return value || "";
}
