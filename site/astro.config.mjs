import { defineConfig } from "astro/config";
import react from "@astrojs/react";

export default defineConfig({
  site: "https://padrosum.github.io",
  base: "/AthenaOs",
  trailingSlash: "always",
  integrations: [react()],
  i18n: { defaultLocale: "tr", locales: ["tr", "en"] },
  devToolbar: { enabled: false },
});
