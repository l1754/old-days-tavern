/** Display-only archive marker removal; never change source cards or rules. */
export function displayCardText(text: string): string {
  return text.replaceAll("$", "");
}
