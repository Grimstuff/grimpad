import { AboutDialog as SharedAboutDialog } from "@grimdeck/kit/AboutDialog";

interface AboutDialogProps {
  open: boolean;
  onClose: () => void;
}

export function AboutDialog({ open, onClose }: AboutDialogProps) {
  return (
    <SharedAboutDialog
      open={open}
      onClose={onClose}
      appName="Grimpad"
      fallbackVersion="0.6.2"
      blurb="A lightweight notepad and code viewer."
      meta="Built with Tauri, React, the Monaco Editor, and MDXEditor."
    />
  );
}
