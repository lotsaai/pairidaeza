import type { Skill } from "pairidaeza/native";
import { fixtures } from "../../lib/fixtures";
import { newId } from "../../lib/id";

export type { Skill } from "pairidaeza/native";

const skills = fixtures.field("skills");

export const allSkills = () => skills();

const NEW_SKILL_TEMPLATE =
  "---\nname: new-skill\ndescription: What this skill does and when to use it.\n---\n\n# New skill\n\nSteps the bot follows.\n";

/** A SKILL.md frontmatter field, or "". */
function frontmatter(content: string, field: string) {
  return content.match(new RegExp(`^${field}:\\s*(.+)$`, "mu"))?.[1].trim() ?? "";
}

/** Adds a skill from the template; resolves with it once saved. */
export function createSkill(): Promise<Skill> {
  const skill: Skill = {
    id: newId(),
    name: "new-skill",
    description: frontmatter(NEW_SKILL_TEMPLATE, "description"),
    content: NEW_SKILL_TEMPLATE,
    source: "user",
  };
  return fixtures.commit({ kind: "skill.create", values: { skills: [...skills(), skill] }, result: skill });
}

/** Saves a user skill's SKILL.md; its name and description come from the frontmatter. */
export const saveSkill = (id: string, content: string): Promise<void> =>
  fixtures.commit({
    kind: "skill.save",
    target: id,
    values: {
      skills: skills().map((k) =>
        k.id === id && k.source === "user"
          ? { ...k, content, name: frontmatter(content, "name") || k.name, description: frontmatter(content, "description") }
          : k,
      ),
    },
  });

export const deleteSkill = (id: string): Promise<void> =>
  fixtures.commit({
    kind: "skill.delete",
    target: id,
    values: { skills: skills().filter((k) => k.id !== id || k.source !== "user") },
  });
