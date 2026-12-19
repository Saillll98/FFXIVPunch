/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{vue,js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        crystal: {
          50: "#eef7ff",
          100: "#d9ecff",
          200: "#bce0ff",
          300: "#8ecbff",
          400: "#59aeff",
          500: "#328cff",
          600: "#1b6cf5",
          700: "#1456e1",
          800: "#1746b6",
          900: "#193e8f",
          950: "#11285c",
        },
      },
      fontFamily: {
        sans: [
          '"Segoe UI Variable"',
          '"Microsoft YaHei UI"',
          '"PingFang SC"',
          "system-ui",
          "sans-serif",
        ],
        mono: ['"Cascadia Mono"', '"Consolas"', "monospace"],
      },
    },
  },
  plugins: [],
};
