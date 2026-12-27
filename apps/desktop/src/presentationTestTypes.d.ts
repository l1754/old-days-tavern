/** Minimal type contract for the one Node API used by presentation tests. */
declare module "node:fs" {
  export function readFileSync(path: URL, encoding: "utf8"): string;
}
