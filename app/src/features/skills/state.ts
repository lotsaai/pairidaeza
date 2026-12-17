import { signal } from "nsh";
import type { Bootstrap, Skill } from "pairidaeza/native";
import { workspace } from "../../lib/fixtures";
import { newId } from "../../lib/id";

export type { Skill } from "pairidaeza/native";

const skills = signal<Skill[]>([]);

export function loadSkills(bootstrap: Bootstrap): void {
  if (workspace.load(bootstrap.user.id, bootstrap.documents.workspace)) skills.set(bootstrap.documents.workspace.state.skills);
}

export const allSkills = () => skills();

const NEW_SKILL_TEMPLATE =
  "---\nname: new-skill\ndescription: What this skill does and when to use it.\n---\n\n# New skill\n\nSteps the bot follows.\n";

function frontmatter(content: string, field: string) {
  return content.match(new RegExp(`^${field}:\\s*(.+)$`, "mu"))?.[1].trim() ?? "";
}

async function saveSkills(next: Skill[]): Promise<void> {
  await workspace.patch({ skills: next });
  skills.set(next);
}

export async function createSkill(): Promise<Skill> {
  const skill: Skill = {
    id: newId(),
    name: "new-skill",
    description: frontmatter(NEW_SKILL_TEMPLATE, "description"),
    content: NEW_SKILL_TEMPLATE,
    source: "user",
  };
  await saveSkills([...skills(), skill]);
  return skill;
}

export const saveSkill = (id: string, content: string): Promise<void> =>
  saveSkills(
    skills().map((k) =>
      k.id === id && k.source === "user"
        ? { ...k, content, name: frontmatter(content, "name") || k.name, description: frontmatter(content, "description") }
        : k,
    ),
  );

export const deleteSkill = (id: string): Promise<void> => saveSkills(skills().filter((k) => k.id !== id || k.source !== "user"));
