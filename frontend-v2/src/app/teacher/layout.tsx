"use client";

import { Navbar } from "@/components/Navbar";
import { usePathname, useRouter } from "next/navigation";
import { useState, useEffect } from "react";
import { AdminSidebar } from "@/components/admin/AdminSidebar";
import { Spinner } from "@/components/ui/spinner";
import { useAuth } from "@/context/AuthContext";

const TEACHER_ROLES = new Set(["teacher", "faculty", "instructor"]);

export default function TeacherLayout({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const router = useRouter();
  const { user, loading } = useAuth();
  const [mobileOpen, setMobileOpen] = useState(false);

  const isTeacher = Boolean(user && (user.isTeacher || TEACHER_ROLES.has(String(user.role || "").toLowerCase())));

  useEffect(() => {
    if (loading) return;
    if (!user) {
      router.replace(`/login?next=${encodeURIComponent(pathname)}`);
    } else if (!isTeacher) {
      router.replace(user.isAdmin ? "/admin/dashboard" : "/dashboard");
    }
  }, [isTeacher, loading, pathname, router, user]);

  if (loading || !isTeacher) {
    return (
      <div className="flex h-screen items-center justify-center bg-background">
        <Spinner className="h-8 w-8 animate-spin text-primary" />
      </div>
    );
  }

  return (
    <div className="admin-shell flex h-screen overflow-hidden bg-background font-sans">
      <AdminSidebar portal="teacher" mobileOpen={mobileOpen} onMobileClose={() => setMobileOpen(false)} />
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <div className="shrink-0">
          <Navbar inline portalMenu={{ open: () => setMobileOpen(true), hideAt: "md" }} />
        </div>
        <main className="admin-main min-h-0 flex-1 overflow-y-auto">{children}</main>
      </div>
    </div>
  );
}
