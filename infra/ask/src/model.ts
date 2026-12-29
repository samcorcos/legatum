// The question, the call to Claude and the check on its reply. No Worker imports, so test/questions.ts runs it in Node.
import Anthropic from "@anthropic-ai/sdk";
import { zodOutputFormat } from "@anthropic-ai/sdk/helpers/zod";
import { z } from "zod";
import { systemFor, type Section } from "./prompt.ts";

export const MODEL = "claude-haiku-5-5";

const Fact = z.strictObject({
  id: z.string().regex(/^[a-z]{2,16}$/),
  question: z.string().min(1).max(120),
  text: z.string().min(1).max(2000),
  can_show: z.boolean(),
});
export const Ask = z.strictObject({ question: z.string().trim().min(1).max(200), facts: z.array(Fact).min(1).max(20) });
export type Ask = z.infer<typeof Ask>;

export const Reply = z.object({
  answer: z.string().nullable(),
  sources: z.array(z.string()),
  show: z.string().nullable(),
  next: z.array(z.string()),
});
export type Reply = z.infer<typeof Reply>;

const numbers = (text: string) => (text.match(/\d+(?:[.,]\d+)*/g) ?? []).map((n) => n.replace(/,/g, ""));

/** The reply as the page may show it, or why it may not. */
export function check(reply: Reply, facts: Ask["facts"], sections: Section[]): { answer: string | null; show: string | null; next: string[] } | string {
  const ids = new Set(facts.map((f) => f.id));
  const next = [...new Set(reply.next)].filter((id) => ids.has(id)).slice(0, 3);
  const answer = reply.answer?.trim();
  if (!answer) return { answer: null, show: null, next };
  if (answer.length > 700) return "too long";
  if (/https?:|www\.|<\/?[a-z]|\]\(|\*\*|^\s*[-#]/im.test(answer)) return "not plain text";
  const sources = reply.sources.map((id) => facts.find((f) => f.id === id)?.text ?? sections.find((s) => s.id === id)?.text);
  if (!sources.length || sources.includes(undefined)) return "unknown source";
  // Its own game's numbers may stand in any answer: the model often uses a fact and lists only the Guide.
  const known = new Set([...facts.map((f) => f.text), ...sources].flatMap((s) => numbers(s!)));
  if (numbers(answer).some((n) => !known.has(n))) return "a number its sources do not hold";
  if (reply.show !== null && !facts.some((f) => f.id === reply.show && f.can_show)) return "unknown place";
  return { answer, show: reply.show, next };
}

/** Why Claude gave no answer. The page has words for each (`TROUBLE` in askClaude.ts), and the daily check reports it. */
export type Trouble = "credit" | "key" | "busy" | "failed";
/** Only the kind leaves here: the SDK's error can hold the request. */
export function troubleOf(e: unknown): Trouble {
  if (!(e instanceof Anthropic.APIError)) return "failed";
  // A billing problem, the month's limit, or a limit set in the Console (a 400 with only its words to go by).
  if (e.status === 402 || /enforced_spend_limit_reached|credit balance|usage limits/i.test(e.message)) return "credit";
  if (e.status === 401 || e.status === 403) return "key";
  return e.status === undefined || e.status === 429 || e.status >= 500 ? "busy" : "failed";
}

export async function askModel(apiKey: string, { question, facts }: Ask, sections: Section[]): Promise<Reply> {
  // Claude can write only ids that exist. The reply is still read as a plain `Reply`, and `check` judges it.
  const id = z.enum([...facts, ...sections].map((s) => s.id)), fact = z.enum(facts.map((f) => f.id));
  const { schema } = zodOutputFormat(Reply.extend({ sources: z.array(id), show: fact.nullable(), next: z.array(fact) }));
  const client = new Anthropic({ apiKey, timeout: 12_000, maxRetries: 0 });
  const message = await client.messages.parse({
    model: MODEL,
    max_tokens: 2048,
    system: [{ type: "text", text: systemFor(sections), cache_control: { type: "ephemeral" } }],
    messages: [{ role: "user", content: `Facts from the player's game:\n${JSON.stringify(facts)}\n\nThe player's question:\n${JSON.stringify(question)}` }],
    output_config: { effort: "low", format: { ...zodOutputFormat(Reply), schema } },
  });
  if (message.stop_reason !== "end_turn" || !message.parsed_output) throw new Error(`no usable reply: ${message.stop_reason}`);
  return message.parsed_output;
}
