import { invoke } from "@tauri-apps/api/core";
import { createUpdater } from "@grimdeck/kit/updates";
import { saveSessionToDisk } from "./session";

export type { UpdatePhase, UpdateState } from "@grimdeck/kit/updates";

export const grimpadUpdater = createUpdater({
  beforeInstall: saveSessionToDisk,
  openReleasesPage: async () => {
    await invoke("open_releases_page");
  },
});

export const {
  useUpdateState,
  checkForUpdates,
  installUpdate,
  openDownloadPage,
  closeUpdateDialog,
} = grimpadUpdater;
