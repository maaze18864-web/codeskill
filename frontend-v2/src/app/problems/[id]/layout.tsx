import type { ReactNode } from "react";
import { Navbar } from "@/components/Navbar";

export default function PracticeLayout({ children }: { children: ReactNode }) {
  return (
    <div className="flex h-dvh min-w-0 flex-col overflow-hidden bg-background">
      <div className="shrink-0"><Navbar inline /></div>
      <div className="min-h-0 min-w-0 flex-1">{children}</div>
    </div>
  );
}
