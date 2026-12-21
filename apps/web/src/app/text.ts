import type { Day, SkillLevel } from "../engine/types";

/** Cell-text helpers matching the Excel conventions in spec 05 (display/entry only). */
export const list = (s: string) => s.split(";").map((x) => x.trim()).filter(Boolean);
export const skillsText = (v: SkillLevel[]) => v.map((s) => `${s.skill}:${s.level}`).join(";");
export function parseSkills(s: string): SkillLevel[] | null {
  const out: SkillLevel[] = [];
  for (const p of list(s)) {
    const [skill, lvl] = p.split(":");
    const level = Number(lvl);
    if (!skill || !Number.isInteger(level) || level < 1 || level > 10) return null;
    out.push({ skill: skill.trim(), level });
  }
  return out;
}
export const anyText = (v: SkillLevel[][]) => v.map((g) => g.map((s) => `${s.skill}:${s.level}`).join("|")).join(";");
export function parseAny(s: string): SkillLevel[][] | null {
  const groups = list(s).map((g) => parseSkills(g.replaceAll("|", ";")));
  return groups.some((g) => g === null) ? null : (groups as SkillLevel[][]);
}
export const DAYS: Day[] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
