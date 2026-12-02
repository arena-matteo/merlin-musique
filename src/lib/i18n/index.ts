import { it } from "./it";
import { en } from "./en";

type Widen<T> = { [K in keyof T]: T[K] extends string ? string : Widen<T[K]> };
/** Shape of every dictionary: same keys as Italian, any string values. */
export type Dict = Widen<typeof it>;
export type Language = "it" | "en";

type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string
    ? `${P}${K}`
    : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];
export type MessageKey = Leaves<Dict>;

export const dictionaries: Record<Language, Dict> = { it, en };

function lookup(dict: Dict, key: string): string | undefined {
  let node: unknown = dict;
  for (const part of key.split(".")) {
    if (node && typeof node === "object" && part in node)
      node = (node as Record<string, unknown>)[part];
    else return undefined;
  }
  return typeof node === "string" ? node : undefined;
}

export function translate(
  lang: Language,
  key: MessageKey,
  params?: Record<string, string | number>,
): string {
  const raw =
    lookup(dictionaries[lang], key) ?? lookup(dictionaries.it, key) ?? key;
  if (!params) return raw;
  return raw.replace(/\{(\w+)\}/g, (m, p: string) =>
    p in params ? String(params[p]) : m,
  );
}

/** Flattened list of keys, used by the parity test. */
export function keysOf(dict: object, prefix = ""): string[] {
  return Object.entries(dict).flatMap(([k, v]) =>
    typeof v === "string"
      ? [`${prefix}${k}`]
      : keysOf(v as object, `${prefix}${k}.`),
  );
}
