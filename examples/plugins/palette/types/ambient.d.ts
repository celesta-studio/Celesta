// What importing a `.palette` file gives a project's TypeScript: Celesta
// includes this for every project that declares the palette plugin.
declare module '*.palette' {
  /** Each name the file gives, to its color as `#rrggbb` in lowercase. */
  const colors: Readonly<Record<string, string>>;
  export default colors;
}
