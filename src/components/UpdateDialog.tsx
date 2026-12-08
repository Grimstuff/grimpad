import { UpdateDialog as SharedUpdateDialog } from "@grimdeck/kit/UpdateDialog";
import { grimpadUpdater } from "../lib/updates";

export function UpdateDialog() {
  return (
    <SharedUpdateDialog
      appName="Grimpad"
      updater={grimpadUpdater}
      installedHint="Grimpad will close, install and reopen. Unsaved tabs in this window come back. Save anything in other Grimpad windows first."
    />
  );
}
