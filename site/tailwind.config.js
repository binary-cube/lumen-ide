// Tailwind for the site: the classes the page uses (site/*.html), dark mode by a class on
// <html> (chosen with the page's button, remembered), the colors from styles.css' variables.
module.exports = {
  // The layout, the pages and what the builder writes into them (its own markup).
  content: ["./site/**/*.html", "./site/build.py"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        page: "rgb(var(--page) / <alpha-value>)",
        raised: "rgb(var(--raised) / <alpha-value>)",
        line: "rgb(var(--line) / <alpha-value>)",
        ink: "rgb(var(--ink) / <alpha-value>)",
        muted: "rgb(var(--muted) / <alpha-value>)",
        faint: "rgb(var(--faint) / <alpha-value>)",
        accent: "rgb(var(--accent) / <alpha-value>)",
      },
      fontFamily: {
        serif: ['"IBM Plex Serif"', "Georgia", "serif"],
        mono: ['"IBM Plex Mono"', "ui-monospace", "Menlo", "monospace"],
        sans: ['"IBM Plex Sans"', "system-ui", "sans-serif"],
      },
      maxWidth: { frame: "1120px" },
    },
  },
};
