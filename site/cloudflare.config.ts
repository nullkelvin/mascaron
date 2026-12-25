import { defineConfig } from "cf/config";

// mascaron.dev: only files, no code on the server
export default defineConfig({
	worker: {
		name: "mascaron",
		compatibilityDate: "2026-12-25",
		domains: ["mascaron.dev"],
		assets: { notFoundHandling: "404-page" },
	},
});
