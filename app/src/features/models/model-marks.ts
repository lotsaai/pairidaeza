// Model makers' marks, drawn beside a model's name in the maker's brand color, or the text color for a maker whose mark is black
//. Simple Icons artwork (CC0), except OpenAI's, from T3 Code (MIT, copyright T3 Tools
// Inc.); each mark belongs to its maker. The shapes are app/assets/marks/*.svg.
import type { ImageAsset } from "nsh";
import anthropic from "../../../assets/marks/anthropic.svg";
import deepseek from "../../../assets/marks/deepseek.svg";
import google from "../../../assets/marks/google.svg";
import meta from "../../../assets/marks/meta.svg";
import minimax from "../../../assets/marks/minimax.svg";
import mistral from "../../../assets/marks/mistral.svg";
import moonshot from "../../../assets/marks/moonshot.svg";
import openai from "../../../assets/marks/openai.svg";
import openrouter from "../../../assets/marks/openrouter.svg";
import qwen from "../../../assets/marks/qwen.svg";
import xai from "../../../assets/marks/xai.svg";

export type ModelMark = {
  src: ImageAsset;
  /** The maker's brand color, which is data; a mark without one is drawn in the text color. */
  color?: string;
  /** The product word the maker puts before every model's name ("Claude"), left off beside the mark. */
  family?: string;
};

const MARKS: Record<string, ModelMark> = {
  anthropic: { src: anthropic, color: "#D97757", family: "Claude" },
  google: { src: google, color: "#8E75B2" },
  meta: { src: meta, color: "#0467DF" },
  mistral: { src: mistral, color: "#FA520F" },
  deepseek: { src: deepseek, color: "#5786FE" },
  xai: { src: xai },
  qwen: { src: qwen, color: "#6950EF" },
  moonshot: { src: moonshot },
  minimax: { src: minimax, color: "#E73562" },
  openrouter: { src: openrouter },
  openai: { src: openai },
};

/** The names a maker goes by in model ids, catalog labels and provider ids, folded to letters and digits. */
const MAKERS: Record<string, string> = {
  anthropic: "anthropic",
  claude: "anthropic",
  openai: "openai",
  openaicodex: "openai",
  chatgpt: "openai",
  gpt: "openai",
  o1: "openai",
  o3: "openai",
  o4: "openai",
  google: "google",
  googlevertex: "google",
  googlegeminicli: "google",
  gemini: "google",
  meta: "meta",
  metallama: "meta",
  llama: "meta",
  mistral: "mistral",
  mistralai: "mistral",
  codestral: "mistral",
  ministral: "mistral",
  pixtral: "mistral",
  deepseek: "deepseek",
  xai: "xai",
  grok: "xai",
  qwen: "qwen",
  moonshot: "moonshot",
  moonshotai: "moonshot",
  kimi: "moonshot",
  minimax: "minimax",
  openrouter: "openrouter",
};

/**
 * The mark of the company that made a model: named by its id's prefix ("anthropic/…" through a router), then its catalog label's
 * ("Anthropic: …"), then its model name's family prefix ("deepseek-…", "gpt-…"), then the provider that runs it.
 */
export function modelMark(model: { provider?: string | null; modelId?: string | null; modelLabel?: string | null }): ModelMark | undefined {
  const leadingToken = (text?: string | null) => text?.split(/[-_.\s/:]/u)[0];
  const leadingWord = (text?: string | null) => text?.match(/^([a-zA-Z]+)/u)?.[1];
  const names = [
    model.modelId?.includes("/") ? model.modelId.split("/")[0] : undefined,
    model.modelLabel?.match(/^([^:]+): /u)?.[1],
    leadingToken(model.modelId),
    leadingWord(model.modelId),
    leadingToken(model.modelLabel),
    leadingWord(model.modelLabel),
    model.provider,
  ];
  for (const name of names) {
    const maker = name ? MAKERS[name.toLowerCase().replace(/[^a-z0-9]/gu, "")] : undefined;
    if (maker) return MARKS[maker];
  }
  return undefined;
}
