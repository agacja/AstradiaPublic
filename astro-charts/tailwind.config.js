// Tailwind v4 is configured in CSS — see src/index.css (@theme + layer imports).
// v4 dropped the JS-config-first model; this file is kept only because some
// tooling still probes for it.
//
// IMPORTANT: preflight is deliberately NOT loaded. index.css imports only
// `tailwindcss/theme.css` + `tailwindcss/utilities.css`, so Tailwind's global
// reset never runs and the 23k lines of App.css (plus native form inputs) stay
// exactly as they are. Utilities are additive: use them for new UI, leave the
// legacy CSS alone.
export default {
  theme: { extend: {} },
  plugins: [],
};
