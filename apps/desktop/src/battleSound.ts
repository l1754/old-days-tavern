import { eighth, tavernStep } from "./tavernScore";
export type Cue =
  | "Drawn"
  | "Played"
  | "Summoned"
  | "Attacked"
  | "Damaged"
  | "Healed"
  | "Died"
  | "TurnStarted"
  | "HeroPower"
  | "Finished"
  | "WeaponEquipped"
  | "WeaponUpgraded"
  | "WeaponBroken"
  | "SecretRevealed"
  | "ShieldLost"
  | "Frozen"
  | "ArmorGained"
  | "Discarded"
  | "Burned"
  | "Tick"
  | "Click"
  | "Select"
  | "Cancel"
  | "SecretPlayed"
  | "SecretDestroyed"
  | "Silenced"
  | "Thawed"
  | "Transformed"
  | "ControlChanged"
  | "Returned"
  | "Created"
  | "CreationFailed"
  | "CopiedSpell"
  | "DamagePrevented"
  | "TauntGained"
  | "ChargeGained"
  | "AttackRedirected"
  | "MulliganDone"
  | "HeroReplaced"
  | "Saved";
const tracks = Object.entries(
  import.meta.glob<string>("../../../assets/tavern/*.ogg", {
    query: "?inline",
    import: "default",
    eager: true,
  }),
)
  .filter(([path]) =>
    /\/(inn|market-day|minstrel-dance|harvest-season|rejoicing)\.ogg$/.test(
      path,
    ),
  )
  .map(([, data]) => data);
export const theme = tracks.length
  ? `Random Mind · ${tracks.length} 首随机轮播`
  : "橡木桌旁";
export const powers: Record<string, number[]> = {
  Mage: [76, 83, 88],
  Warrior: [38, 45],
  Hunter: [79, 72],
  Rogue: [81, 85],
  Paladin: [60, 67, 76],
  Shaman: [50, 57, 62, 69],
  Priest: [69, 76, 81],
  Warlock: [52, 49, 40],
  Druid: [55, 62, 67],
};
type SoundContext = {
  hero?: string;
  spell?: string;
  weapon?: boolean;
  amount?: number;
  fatigue?: boolean;
  outcome?: "won" | "lost" | "draw";
};
const hz = (n: number) => 440 * 2 ** ((n - 69) / 12);

export class BattleSound {
  private ctx = new AudioContext();
  private music = this.ctx.createGain();
  private instruments = this.ctx.createGain();
  private effects = this.ctx.createGain();
  private loop?: AudioBufferSourceNode;
  private loading = false;
  private playlist = tracks.slice();
  private remaining: string[] = [];
  private previous = "";
  private room = this.ctx.createGain();
  private roomTimer?: number;
  private disposed = false;
  private musicLevel = 0;
  private timer?: number;
  private next = 0;
  private step = 0;
  private strings = this.ctx.createPeriodicWave(
    new Float32Array(10),
    Float32Array.of(0, 1, 0.54, 0.31, 0.13, 0.19, 0.08, 0.057, 0.026, 0.01),
  );
  private pipe = this.ctx.createPeriodicWave(
    new Float32Array(5),
    Float32Array.of(0, 1, 0.13, 0.065, 0.016),
  );
  private noise = this.ctx.createBuffer(
    1,
    Math.ceil(this.ctx.sampleRate * 0.6),
    this.ctx.sampleRate,
  );
  constructor() {
    const samples = this.noise.getChannelData(0);
    for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1;
    // Short, filtered room reflections stay behind the dry instruments.
    for (const [seconds, level] of [
      [0.071, 0.13],
      [0.156, 0.09],
      [0.284, 0.055],
    ]) {
      const delay = this.ctx.createDelay(),
        reflection = this.ctx.createGain(),
        wall = this.ctx.createBiquadFilter();
      delay.delayTime.value = seconds;
      wall.frequency.value = 1650;
      reflection.gain.value = level;
      this.instruments
        .connect(delay)
        .connect(wall)
        .connect(reflection)
        .connect(this.music);
    }
    this.music.gain.value = 0;
    this.instruments.connect(this.music);
    this.effects.gain.value = 0;
    const limiter = this.ctx.createDynamicsCompressor();
    limiter.connect(this.ctx.destination);
    this.music.connect(limiter);
    this.effects.connect(limiter);
    this.room.gain.value = 0;
    this.room.connect(limiter);
  }
  private async nextTrack() {
    if (
      this.loading ||
      this.loop ||
      !this.musicLevel ||
      this.disposed ||
      !this.playlist.length
    )
      return;
    if (!this.remaining.length) {
      this.remaining = this.playlist.slice();
      for (let i = this.remaining.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [this.remaining[i], this.remaining[j]] = [
          this.remaining[j],
          this.remaining[i],
        ];
      }
      if (this.remaining.length > 1 && this.remaining.at(-1) === this.previous)
        this.remaining.reverse();
    }
    const data = this.remaining.pop()!;
    this.loading = true;
    try {
      const bytes = Uint8Array.from(atob(data.split(",")[1]), (c) =>
        c.charCodeAt(0),
      );
      const buffer = await this.ctx.decodeAudioData(bytes.buffer);
      if (this.disposed) return;
      const src = this.ctx.createBufferSource();
      src.buffer = buffer;
      src.connect(this.music);
      src.onended = () => {
        this.loop = undefined;
        this.updateScore();
      };
      src.start();
      this.loop = src;
      this.previous = data;
    } catch {
      this.playlist = this.playlist.filter((v) => v !== data);
    } finally {
      this.loading = false;
      if (!this.loop && !this.disposed) this.updateScore();
    }
  }
  // Quiet fire, distant murmur and occasional glass resonance.
  private ambience = () => {
    const t = this.ctx.currentTime;
    for (let i = 0; i < 5; i++) {
      const at = t + i * 0.23;
      this.rustle(this.room, at, 320 + Math.random() * 160, 0.36, 0.21);
      if (Math.random() < 0.42)
        this.rustle(this.room, at + 0.08, 2100, 0.03, 0.095);
    }
    if (Math.random() < 0.14) {
      this.tone(this.room, t, 1160, 0.5, 0.065);
      this.tone(this.room, t + 0.058, 1742, 0.35, 0.04);
    }
  };
  resume() {
    if (this.ctx.state === "suspended") void this.ctx.resume().catch(() => {});
  }
  dispose() {
    this.disposed = true;
    window.clearInterval(this.roomTimer);
    if (this.loop) {
      this.loop.onended = null;
      this.loop.stop();
    }
    window.clearInterval(this.timer);
    void this.ctx.close().catch(() => {});
  }
  private tone(
    bus: GainNode,
    at: number,
    pitch: number,
    length: number,
    volume: number,
    type: OscillatorType = "sine",
    end = pitch,
  ) {
    const osc = this.ctx.createOscillator(),
      gain = this.ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(pitch, at);
    osc.frequency.exponentialRampToValueAtTime(end, at + length);
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(volume, at + 0.009);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
    osc.connect(gain).connect(bus);
    osc.start(at);
    osc.stop(at + length + 0.02);
  }
  // A pair of slightly detuned strings with a bright attack and a darker tail.
  private pluck(
    at: number,
    note: number,
    level: number,
    pan: number,
    length = 1.1,
  ) {
    const filter = this.ctx.createBiquadFilter(),
      env = this.ctx.createGain();
    const stereo = this.ctx.createStereoPanner();
    stereo.pan.value = pan;
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(Math.min(5200, hz(note) * 10 + 800), at);
    filter.frequency.exponentialRampToValueAtTime(hz(note) * 1.6, at + 0.19);
    filter.Q.value = 0.48;
    env.gain.setValueAtTime(0, at);
    env.gain.linearRampToValueAtTime(level, at + 0.005);
    env.gain.exponentialRampToValueAtTime(level * 0.36, at + 0.13);
    env.gain.exponentialRampToValueAtTime(0.0001, at + length);
    filter.connect(env).connect(stereo).connect(this.instruments);
    for (const cents of [-4, 4]) {
      const string = this.ctx.createOscillator();
      string.setPeriodicWave(this.strings);
      string.frequency.value = hz(note);
      string.detune.setValueAtTime(cents + 7, at);
      string.detune.linearRampToValueAtTime(cents, at + 0.045);
      string.connect(filter);
      string.start(at + (cents > 0 ? 0.003 : 0));
      string.stop(at + length);
    }
  }
  private whistle(at: number, note: number, duration: number) {
    const pipe = this.ctx.createOscillator(),
      env = this.ctx.createGain();
    pipe.setPeriodicWave(this.pipe);
    pipe.frequency.value = hz(note);
    pipe.detune.setValueAtTime(-13, at);
    pipe.detune.linearRampToValueAtTime(0, at + 0.048);
    const vibrato = this.ctx.createOscillator(),
      depth = this.ctx.createGain();
    vibrato.frequency.value = 5.1;
    depth.gain.setValueAtTime(0, at);
    depth.gain.linearRampToValueAtTime(8, at + 0.32);
    vibrato.connect(depth).connect(pipe.detune);
    const end = at + duration;
    env.gain.setValueAtTime(0, at);
    env.gain.linearRampToValueAtTime(0.095, at + 0.048);
    env.gain.linearRampToValueAtTime(0.07, end - 0.045);
    env.gain.linearRampToValueAtTime(0, end + 0.04);
    pipe.connect(env).connect(this.instruments);
    pipe.start(at);
    vibrato.start(at);
    pipe.stop(end + 0.05);
    vibrato.stop(end + 0.05);
    this.rustle(this.music, at, 2400, 0.07, 0.027);
  }
  private rustle(
    bus: GainNode,
    at: number,
    pitch: number,
    duration: number,
    level: number,
  ) {
    const src = this.ctx.createBufferSource(),
      filter = this.ctx.createBiquadFilter(),
      env = this.ctx.createGain();
    src.buffer = this.noise;
    filter.type = "bandpass";
    filter.Q.value = 0.86;
    filter.frequency.setValueAtTime(pitch, at);
    filter.frequency.exponentialRampToValueAtTime(pitch * 0.38, at + duration);
    env.gain.setValueAtTime(0, at);
    env.gain.linearRampToValueAtTime(level, at + duration * 0.16);
    env.gain.exponentialRampToValueAtTime(0.0001, at + duration);
    src.connect(filter).connect(env).connect(bus);
    src.start(at, Math.random() * 0.1, duration);
  }
  // Look ahead on the audio clock so rendering and AI polling cannot set the tempo.
  private schedule = () => {
    const now = this.ctx.currentTime;
    if (this.next < now) this.next = now + 0.025;
    while (this.next < now + 0.3) {
      const { bar, beat, strings, note, length, flute } = tavernStep(
        this.step++,
      );
      const at = this.next + [0, 0.013, -0.004, 0.003, 0.016, -0.003][beat];
      const down = beat === 0;
      const cadence = bar % 8 === 7;
      if (down || beat === 3) {
        this.pluck(at, strings[down ? 0 : 1], down ? 0.25 : 0.18, -0.12, 1.42);
        if (bar >= 4 && bar < 31 && !cadence) {
          this.tone(
            this.music,
            at,
            down ? 132 : 174,
            0.23,
            down ? 0.19 : 0.09,
            "sine",
            down ? 64 : 88,
          );
          this.rustle(this.music, at, down ? 750 : 1700, 0.105, 0.1);
        }
      }
      if (!(cadence && beat >= 3)) {
        if (beat === 3 || (down && flute)) {
          for (let i = 2; i <= 4; i++)
            this.pluck(at + 0.016 * (i - 2), strings[i], 0.06, -0.32, 0.83);
        } else if (!down && (beat !== 5 || bar % 2 === 0)) {
          const index = beat === 2 ? 4 : beat === 5 ? 2 : 3;
          this.pluck(at, strings[index], 0.085, -0.32, 0.85);
        }
      }
      if (note > 0) {
        if (flute) this.whistle(at + 0.008, note + 12, length * eighth - 0.03);
        else
          this.pluck(
            at + 0.009,
            note,
            down ? 0.245 : 0.205,
            0.25,
            0.85 + length * 0.18,
          );
      }
      this.next += eighth;
    }
  };
  levels(effects: number, music: number, room = 0) {
    this.room.gain.setTargetAtTime(room / 100, this.ctx.currentTime, 0.08);
    if (room && this.roomTimer === undefined) {
      this.ambience();
      this.roomTimer = window.setInterval(this.ambience, 1150);
    }
    if (!room) {
      window.clearInterval(this.roomTimer);
      this.roomTimer = undefined;
    }
    const now = this.ctx.currentTime;
    this.effects.gain.setTargetAtTime(effects / 100, now, 0.018);
    this.music.gain.setTargetAtTime(music / 100, now, 0.04);
    this.musicLevel = music;
    this.updateScore();
  }
  private updateScore() {
    if (this.disposed) return;
    if (this.playlist.length) {
      void this.nextTrack();
      return;
    }
    const now = this.ctx.currentTime,
      music = this.musicLevel;
    if (music > 0 && this.timer === undefined) {
      this.next = now + 0.03;
      this.schedule();
      this.timer = window.setInterval(this.schedule, 90);
    } else if (!music && this.timer !== undefined) {
      window.clearInterval(this.timer);
      this.timer = undefined;
    }
  }
  play(cue: Cue, detail: SoundContext = {}) {
    const at = this.ctx.currentTime + 0.008;
    const hit = (
      pitch: number,
      end: number,
      length: number,
      amp = 0.32,
      delay = 0,
    ) =>
      this.tone(this.effects, at + delay, pitch, length, amp, "triangle", end);
    const bells = (...notes: number[]) =>
      notes.forEach((note, i) =>
        this.tone(this.effects, at + i * 0.079, hz(note), 0.56, 0.21),
      );
    const oak = (delay: number, weight: number) => {
      const t = at + delay;
      this.rustle(this.effects, t, 940, 0.055, 0.24);
      for (const [pitch, duration, level] of [
        [118, 0.23, 0.35],
        [287, 0.12, 0.2],
        [641, 0.065, 0.095],
      ])
        this.tone(
          this.effects,
          t,
          pitch * weight,
          duration,
          level,
          "sine",
          pitch * weight * 0.92,
        );
    };
    switch (cue) {
      case "Click":
        hit(470, 270, 0.052, 0.085);
        break;
      case "Cancel":
        hit(320, 150, 0.09, 0.12);
        break;
      case "Select":
        this.rustle(this.effects, at, 3400, 0.1, 0.18);
        hit(320, 462, 0.09, 0.1);
        break;
      case "Saved":
        bells(62, 69);
        break;
      case "Tick":
        hit(700, 388, 0.055, 0.105);
        break;
      case "Drawn":
        this.rustle(this.effects, at, 5500, 0.16, 0.28);
        this.rustle(this.effects, at + 0.09, 1720, 0.23, 0.25);
        hit(345, 182, 0.07, 0.09, 0.22);
        break;
      case "Played": {
        if (detail.spell) {
          const n = detail.spell;
          const ice = /冰|霜|雪|寒/.test(n),
            fire = /炎|火|焰|爆炸/.test(n),
            nature = /自然|藤|根|野性|树|生长/.test(n),
            dark = /暗|影|恶魔|灵魂|诅咒/.test(n);
          this.rustle(
            this.effects,
            at,
            fire ? 950 : ice ? 7100 : 2500,
            0.32,
            0.38,
          );
          if (fire) hit(182, 36, 0.36, 0.37);
          else if (ice) bells(86, 93, 98);
          else if (dark) hit(288, 63, 0.5, 0.23);
          else if (nature) bells(57, 64, 69);
          else bells(67, 74);
        } else {
          this.rustle(this.effects, at, 1800, 0.13, 0.21);
          oak(0.075, 1.16);
        }
        break;
      }
      case "Summoned":
        hit(111, 42, 0.27, 0.27);
        this.rustle(this.effects, at, 620, 0.28, 0.23);
        break;
      case "Attacked":
        this.rustle(this.effects, at, 2000, 0.16, 0.33);
        oak(0.115, 0.83);
        if (detail.weapon) {
          this.tone(this.effects, at + 0.116, 1386, 0.24, 0.1);
          this.tone(this.effects, at + 0.117, 2213, 0.15, 0.06);
        }
        break;
      case "Damaged": {
        const strength = Math.min(1, Math.max(0.25, (detail.amount ?? 2) / 6));
        if (detail.fatigue) bells(48, 41);
        this.rustle(this.effects, at, 1400, 0.15, 0.28 * strength);
        hit(
          186 - 70 * strength,
          40,
          0.13 + 0.17 * strength,
          0.18 + 0.27 * strength,
        );
        break;
      }
      case "Died":
        this.rustle(this.effects, at, 850, 0.33, 0.35);
        oak(0.03, 0.72);
        hit(145, 38, 0.38, 0.19, 0.09);
        break;
      case "Healed":
        bells(69, 76, 81, 85);
        break;
      case "HeroPower":
        bells(...(powers[detail.hero ?? ""] ?? [57, 64, 72]));
        break;
      case "TurnStarted":
        oak(0, 1);
        this.tone(this.effects, at + 0.09, 587, 0.91, 0.19);
        this.tone(this.effects, at + 0.1, 881, 0.7, 0.095);
        break;
      case "Finished": {
        // A short cadence leaves a gap after the last combat impact.
        const won = detail.outcome === "won";
        const lost = detail.outcome === "lost";
        const notes = won
          ? [50, 57, 62, 66, 69, 74]
          : lost
            ? [62, 60, 57, 53, 50]
            : [55, 62, 60, 55];
        const beat = won ? 0.145 : lost ? 0.24 : 0.19;
        const start = at + 0.14;
        if (won) {
          oak(0.12, 1);
          oak(0.41, 1.14);
        }
        if (lost) hit(117, 40, 0.68, 0.24, 0.08);
        notes.forEach((note, i) => {
          const t = start + i * beat;
          const length = i === notes.length - 1 ? 1.05 : beat * 2;
          this.tone(
            this.effects,
            t,
            hz(note),
            length,
            0.19,
            won ? "triangle" : "sine",
          );
          this.tone(this.effects, t, hz(note - 12), length, 0.12);
        });
        const chord = won ? [50, 57, 66] : lost ? [38, 45, 53] : [43, 50];
        for (const note of chord)
          this.tone(
            this.effects,
            start + beat * (notes.length - 1),
            hz(note),
            1.18,
            0.095,
          );
        break;
      }
      case "WeaponEquipped":
      case "WeaponUpgraded":
      case "ArmorGained":
        oak(0, 0.92);
        bells(
          ...(cue === "ArmorGained"
            ? [53, 60]
            : cue === "WeaponEquipped"
              ? [76, 83]
              : [79, 83, 88]),
        );
        break;
      case "WeaponBroken":
      case "ShieldLost":
        this.rustle(this.effects, at, 5800, 0.23, 0.34);
        bells(...(cue === "WeaponBroken" ? [80, 69, 50] : [91, 86, 79]));
        break;
      case "SecretPlayed":
        this.rustle(this.effects, at, 1950, 0.23, 0.14);
        hit(242, 392, 0.21, 0.12);
        break;
      case "SecretDestroyed":
        bells(71, 65, 59);
        break;
      case "Silenced":
        this.rustle(this.effects, at, 4100, 0.17, 0.19);
        hit(412, 68, 0.16, 0.13);
        break;
      case "Thawed":
        this.rustle(this.effects, at, 5400, 0.12, 0.12);
        hit(1300, 770, 0.08, 0.085);
        hit(1060, 600, 0.1, 0.074, 0.06);
        break;
      case "Transformed":
        hit(210, 780, 0.115, 0.14);
        hit(780, 244, 0.17, 0.16, 0.1);
        break;
      case "ControlChanged":
        bells(64, 57, 69);
        break;
      case "Returned":
        this.rustle(this.effects, at, 2400, 0.16, 0.21);
        hit(180, 459, 0.15, 0.12);
        break;
      case "Created":
        hit(510, 690, 0.12, 0.1);
        hit(740, 930, 0.14, 0.08, 0.06);
        break;
      case "CreationFailed":
        hit(260, 96, 0.11, 0.14);
        break;
      case "CopiedSpell":
        bells(74, 81, 74);
        break;
      case "DamagePrevented":
        hit(525, 274, 0.145, 0.2);
        hit(850, 560, 0.1, 0.08, 0.03);
        break;
      case "TauntGained":
        oak(0, 0.85);
        hit(180, 214, 0.19, 0.14, 0.05);
        break;
      case "ChargeGained":
        this.rustle(this.effects, at, 1740, 0.19, 0.2);
        hit(114, 365, 0.12, 0.13);
        break;
      case "AttackRedirected":
        hit(510, 1080, 0.09, 0.11);
        hit(1080, 374, 0.12, 0.1, 0.08);
        break;
      case "MulliganDone":
        for (const delay of [0, 0.05, 0.095])
          this.rustle(this.effects, at + delay, 2900, 0.1, 0.14);
        break;
      case "HeroReplaced":
        oak(0, 0.68);
        bells(45, 52, 57, 60);
        break;
      case "SecretRevealed":
        bells(57, 63, 69, 75);
        break;
      case "Frozen":
        bells(88, 93, 100);
        this.rustle(this.effects, at, 6700, 0.32, 0.22);
        break;
      case "Burned":
      case "Discarded":
        this.rustle(
          this.effects,
          at,
          cue === "Burned" ? 1100 : 3500,
          0.32,
          0.39,
        );
        hit(211, 65, 0.18, 0.14);
        break;
    }
  }
}
