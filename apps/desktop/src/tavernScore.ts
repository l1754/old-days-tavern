// 《橡木桌旁》 — original 6/8 dance. Each bar has two pulses.
// Notes use MIDI numbers. A dash sustains the previous note, zero is a rest.
const chords = {
  Dm: [38, 45, 53, 57, 62],
  C: [36, 43, 52, 55, 60],
  G: [43, 50, 55, 59, 62],
  F: [41, 48, 53, 57, 60],
  Bb: [34, 41, 53, 58, 62],
  Am: [45, 52, 57, 60, 64],
  A: [45, 52, 57, 61, 64],
};
type Bar = [
  keyof typeof chords,
  number,
  number,
  number,
  number,
  number,
  number,
];
const tie = -1;
const theme: Bar[] = [
  ["Dm", 62, tie, 65, 69, tie, 67],
  ["C", 64, tie, 60, 62, 64, 67],
  ["G", 71, tie, 69, 67, 64, 62],
  ["Dm", 65, tie, tie, 62, tie, 0],
  ["F", 65, 67, 69, 72, tie, 69],
  ["C", 67, tie, 64, 60, tie, 62],
  ["G", 59, 62, 67, 71, tie, 69],
  ["A", 69, tie, tie, 0, 64, 61],
];
const answer: Bar[] = [
  ["Dm", 62, 64, 65, 69, tie, 72],
  ["C", 76, tie, 74, 72, tie, 67],
  ["Bb", 70, 69, 67, 65, tie, 62],
  ["F", 60, tie, 65, 69, tie, 0],
  ["G", 67, 69, 71, 74, tie, 71],
  ["Am", 72, tie, 69, 64, 65, 67],
  ["A", 69, tie, 64, 61, tie, 64],
  ["Dm", 62, tie, tie, tie, 0, 0],
];
const bridge: Bar[] = [
  ["F", 72, tie, 69, 65, 67, 69],
  ["Bb", 70, tie, 65, 62, tie, 0],
  ["C", 64, 65, 67, 72, 71, 67],
  ["Am", 69, tie, tie, 64, tie, 0],
  ["Bb", 62, tie, 65, 70, 69, 65],
  ["F", 69, tie, 67, 65, 64, 60],
  ["G", 59, 62, 67, 71, tie, 74],
  ["A", 73, tie, 69, 0, 64, 61],
];
const score = [
  ...theme,
  ...answer,
  ...bridge,
  ...theme.slice(0, 4),
  ...answer.slice(4),
];
export const barCount = score.length;
export const eighth = 60 / 84 / 3;
export function tavernStep(step: number) {
  const bar = Math.floor(step / 6) % barCount;
  const beat = step % 6;
  const [chord, ...notes] = score[bar];
  let length = 1;
  while (notes[beat + length] === tie) length++;
  const flute = (bar >= 8 && bar < 16) || (bar >= 24 && bar < 31);
  return {
    bar,
    beat,
    strings: chords[chord],
    note: notes[beat],
    length,
    flute,
  };
}
