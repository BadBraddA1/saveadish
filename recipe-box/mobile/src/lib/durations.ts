export type StepDuration = {
  seconds: number;
  label: string;
};

export function findDurations(text: string): StepDuration[] {
  const found: StepDuration[] = [];
  const pattern = /(?:(\d+)\s*(?:-|–|to)\s*)?(\d+(?:\.\d+)?)\s*(hours?|hrs?|minutes?|mins?|seconds?|secs?)\b/gi;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(text))) {
    const unit = match[3].toLowerCase();
    const scale = unit.startsWith("h") ? 3600 : unit.startsWith("s") ? 1 : 60;
    const low = match[1] ? Number(match[1]) : null;
    const high = Number(match[2]);
    const seconds = Math.round((low == null ? high : Math.max(low, high)) * scale);
    if (seconds > 0) {
      found.push({ seconds, label: match[0].replace(/\s+/g, " ") });
    }
  }
  return found;
}

export function formatRemain(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  if (hours) return `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}`;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}
