import type { Bot } from "pairidaeza/native";

export type { Bot, BotComputerMode as ComputerMode } from "pairidaeza/native";

/** What the user edits of a bot, and what its endpoint takes: a bot without its identity and bookkeeping. */
export type BotDefinition = Omit<Bot, "id" | "spaceId" | "revision" | "createdAt" | "updatedAt" | "parentBotId" | "isDefault">;

export function definition(bot: Bot): BotDefinition {
  return {
    name: bot.name,
    description: bot.description,
    instructions: bot.instructions,
    color: bot.color,
    avatarSet: bot.avatarSet,
    notifyOnFinish: bot.notifyOnFinish,
    computerMode: bot.computerMode,
    model: bot.model,
    thinkingLevel: bot.thinkingLevel,
    memoryScope: bot.memoryScope,
    voiceId: bot.voiceId,
    autoSpeak: bot.autoSpeak,
    teamChatAmbientEnabled: bot.teamChatAmbientEnabled,
    teamChatRules: bot.teamChatRules,
    crossSpaceCommunication: bot.crossSpaceCommunication,
    dailyCheckIns: bot.dailyCheckIns,
    fleetManagement: bot.fleetManagement,
    replyMode: bot.replyMode,
    disabledBuiltinTools: bot.disabledBuiltinTools,
  };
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
