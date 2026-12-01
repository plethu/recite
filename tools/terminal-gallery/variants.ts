// Terminal setups a capture is drawn under. Recite only speaks the 16 ANSI colours, so the theme
// decides what plum (magenta) and teal (cyan) actually look like; a dark and a light theme catch
// ink that only reads on one of them.

export interface Theme {
  background: string;
  foreground: string;
  cursor: string;
  black: string;
  red: string;
  green: string;
  yellow: string;
  blue: string;
  magenta: string;
  cyan: string;
  white: string;
  brightBlack: string;
  brightRed: string;
  brightGreen: string;
  brightYellow: string;
  brightBlue: string;
  brightMagenta: string;
  brightCyan: string;
  brightWhite: string;
}

export interface Variant {
  theme: Theme;
  env: Record<string, string>;
  /// Contents of the `RECITE_CONFIG` file the command runs with.
  config: string;
}

const DARK: Theme = {
  background: "#1f1d2b",
  foreground: "#d9d4e6",
  cursor: "#d9d4e6",
  black: "#2b2838",
  red: "#e0707a",
  green: "#8ec07c",
  yellow: "#e5c07b",
  blue: "#7aa2e0",
  magenta: "#c79bd8",
  cyan: "#6fc1c0",
  white: "#bfb9cc",
  brightBlack: "#6c6680",
  brightRed: "#f08a93",
  brightGreen: "#a6d394",
  brightYellow: "#f0d090",
  brightBlue: "#94b6ec",
  brightMagenta: "#dab3e8",
  brightCyan: "#8ad4d3",
  brightWhite: "#f2eff8",
};

const LIGHT: Theme = {
  background: "#fbf8f1",
  foreground: "#2e2a33",
  cursor: "#2e2a33",
  black: "#2e2a33",
  red: "#b3303c",
  green: "#3f7a2e",
  yellow: "#8a6a10",
  blue: "#2f5fa8",
  magenta: "#8e3a8a",
  cyan: "#1d7472",
  white: "#d8d3ca",
  brightBlack: "#77727d",
  brightRed: "#c8414d",
  brightGreen: "#4f8f3c",
  brightYellow: "#9c7a18",
  brightBlue: "#3d70bd",
  brightMagenta: "#a04c9c",
  brightCyan: "#278784",
  brightWhite: "#ffffff",
};

export const VARIANTS: Record<string, Variant> = {
  dark: { theme: DARK, env: {}, config: "" },
  light: { theme: LIGHT, env: {}, config: "" },
  "no-color": { theme: DARK, env: { NO_COLOR: "1" }, config: "" },
  accessible: { theme: DARK, env: {}, config: '[ui]\ncontrast = "accessible"\n' },
};
