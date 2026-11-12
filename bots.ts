export type ComputerMode = "team" | "dedicated";
export interface BotDefinition {
  name: string;
  description: string;
  instructions: string;
  color: string;
  avatarSet: "organic" | "pairidaeza" | null;
  notifyOnFinish: boolean;
  computerMode: ComputerMode;
  model: { provider: string; id: string } | null;
  thinkingLevel: "off" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max" | null;
  memoryScope: "isolated" | "shared" | null;
  voiceId: string | null;
  autoSpeak: boolean;
  teamChatAmbientEnabled: boolean;
  teamChatRules: string;
  crossSpaceCommunication: boolean;
  dailyCheckIns: boolean;
  fleetManagement: boolean;
  replyMode: "chat" | "messages";
  disabledBuiltinTools: string[];
}
export interface Bot extends BotDefinition {
  id: string;
  spaceId: string;
  revision: number;
  createdAt: string;
  updatedAt: string;
  parentBotId: string | null;
  /** The owner's default bot: editable, never deletable. */
  isDefault: boolean;
}

export function definition(bot: Bot): BotDefinition {
  const { id, spaceId, revision, createdAt, updatedAt, parentBotId, isDefault, ...value } = bot;
  return value;
}

export function newDefinition(name: string, color: string, instructions = ""): BotDefinition {
  return {
    name: name.trim(),
    description: "",
    instructions,
    color,
    avatarSet: null,
    notifyOnFinish: true,
    computerMode: "team",
    model: null,
    thinkingLevel: null,
    memoryScope: null,
    voiceId: null,
    autoSpeak: false,
    teamChatAmbientEnabled: false,
    teamChatRules: "",
    crossSpaceCommunication: true,
    dailyCheckIns: true,
    fleetManagement: true,
    replyMode: "chat",
    disabledBuiltinTools: [],
  };
}

export function parseBot(value: unknown): Bot {
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Error("Invalid bot response");
  const v = value as Record<string, unknown>;
  const string = (key: string): string => {
    const x = v[key];
    if (typeof x !== "string") throw new Error("Invalid bot response");
    return x;
  };
  const bool = (key: string): boolean => {
    const x = v[key];
    if (typeof x !== "boolean") throw new Error("Invalid bot response");
    return x;
  };
  const nullable = (key: string): string | null => {
    if (v[key] === null || v[key] === undefined) return null;
    return string(key);
  };
  const choice = <T extends string>(key: string, choices: readonly T[], optional = false): T | null => {
    const x = nullable(key);
    if (x === null && optional) return null;
    const found = choices.find((item) => item === x);
    if (!found) throw new Error("Invalid bot response");
    return found;
  };
  let model: BotDefinition["model"] = null;
  if (v.model !== null && v.model !== undefined) {
    if (typeof v.model !== "object" || Array.isArray(v.model)) throw new Error("Invalid bot response");
    const m = v.model as Record<string, unknown>;
    if (typeof m.provider !== "string" || typeof m.id !== "string") throw new Error("Invalid bot response");
    model = { provider: m.provider, id: m.id };
  }
  if (
    typeof v.revision !== "number" ||
    !Number.isSafeInteger(v.revision) ||
    !Array.isArray(v.disabledBuiltinTools) ||
    !v.disabledBuiltinTools.every((x) => typeof x === "string")
  )
    throw new Error("Invalid bot response");
  return {
    id: string("id"),
    spaceId: string("spaceId"),
    revision: v.revision,
    createdAt: string("createdAt"),
    updatedAt: string("updatedAt"),
    isDefault: bool("isDefault"),
    parentBotId: nullable("parentBotId"),
    name: string("name"),
    description: string("description"),
    instructions: string("instructions"),
    color: string("color"),
    avatarSet: choice("avatarSet", ["organic", "pairidaeza"] as const, true),
    notifyOnFinish: bool("notifyOnFinish"),
    computerMode: choice("computerMode", ["team", "dedicated"] as const)!,
    model,
    thinkingLevel: choice("thinkingLevel", ["off", "minimal", "low", "medium", "high", "xhigh", "max"] as const, true),
    memoryScope: choice("memoryScope", ["isolated", "shared"] as const, true),
    voiceId: nullable("voiceId"),
    autoSpeak: bool("autoSpeak"),
    teamChatAmbientEnabled: bool("teamChatAmbientEnabled"),
    teamChatRules: string("teamChatRules"),
    crossSpaceCommunication: bool("crossSpaceCommunication"),
    dailyCheckIns: bool("dailyCheckIns"),
    fleetManagement: bool("fleetManagement"),
    replyMode: choice("replyMode", ["chat", "messages"] as const)!,
    disabledBuiltinTools: v.disabledBuiltinTools,
  };
}
export function parseBots(value: unknown): Bot[] {
  if (!Array.isArray(value)) throw new Error("Invalid bot list");
  return value.map(parseBot);
}
