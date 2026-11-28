"use client";

import { Dialog } from "@base-ui/react/dialog";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useState, useSyncExternalStore } from "react";
import {
  ArrowRight, BarChart3, BriefcaseBusiness, ClipboardList, Code2, Compass, LayoutDashboard,
  LogOut, Menu, Presentation, ShieldCheck, Trophy, User, X,
} from "lucide-react";
import { BrandLogo } from "@/components/BrandLogo";
import { ThemeToggle } from "@/components/ThemeToggle";
import { useAuth } from "@/context/AuthContext";

const platformLinks = [
  { name: "Learning", href: "/learning", icon: Compass },
  { name: "Problems", href: "/problems", icon: Code2 },
  { name: "Assessments", href: "/assessments", icon: ClipboardList },
  { name: "Placements", href: "/placements", icon: BriefcaseBusiness },
  { name: "Contests", href: "/contests", icon: Trophy },
  { name: "Contests Leaderboard", href: "/contests/leaderboard", icon: BarChart3 },
  { name: "Leaderboard", href: "/leaderboard", icon: BarChart3 },
  { name: "Dashboard", href: "/dashboard", icon: LayoutDashboard },
];

const menuButton = "pointer-events-auto grid size-12 shrink-0 place-items-center rounded-full border border-border/80 bg-card text-foreground shadow-sm transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary";
const logoWidth = "w-40 min-[360px]:w-44 sm:w-52";
const logoPill = "pointer-events-auto inline-flex h-12 shrink-0 items-center rounded-xl border border-border/80 bg-card px-3 shadow-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary";
const accountAction = "flex min-h-11 w-full items-center gap-3 rounded-xl px-3 text-sm font-medium transition-colors hover:bg-muted focus-visible:outline-2 focus-visible:outline-primary [&_svg]:size-4 [&_svg]:shrink-0";
const subscribeHydration = () => () => {};

interface NavbarProps {
  inline?: boolean;
  assessmentPreview?: boolean;
  portalMenu?: { open: () => void; hideAt: "md" | "lg" };
  signOutPath?: string;
}

export function Navbar({ inline = false, assessmentPreview = false, portalMenu, signOutPath = "/login" }: NavbarProps = {}) {
  const pathname = usePathname() ?? "";
  const router = useRouter();
  const { user, logout } = useAuth();
  const mounted = useSyncExternalStore(subscribeHydration, () => true, () => false);
  const [openPath, setOpenPath] = useState<string | null>(null);
  const menuOpen = openPath !== null && openPath === pathname;
  const closeMenu = () => setOpenPath(null);

  const isPortal = /^\/(admin|teacher|campus|company)(?:\/|$)/.test(pathname) && pathname !== "/admin/login";
  const isPracticeWorkspace = /^\/problems\/[^/]+$/.test(pathname);
  const isSecureWorkspace = pathname.startsWith("/lockdown-") || pathname.includes("/take") ||
    pathname.endsWith("/attempt") || /^\/contest\/[^/]+$/.test(pathname);

  if (!mounted || !pathname || isSecureWorkspace ||
    (!inline && !assessmentPreview && (isPortal || isPracticeWorkspace))) {
    return null;
  }

  const isTeacher = Boolean(user && (
    user.isTeacher || ["teacher", "faculty", "instructor"].includes(String(user.role || "").toLowerCase())
  ));
  const navigation = assessmentPreview
    ? platformLinks.map((link) => link.href === "/assessments" ? { ...link, href: "/admin/assessments" } : link)
    : platformLinks;
  const activeLink = navigation.findLast(({ href }) => pathname === href || pathname.startsWith(`${href}/`));

  return (
    <Dialog.Root open={menuOpen} onOpenChange={open => setOpenPath(open ? pathname : null)}>
      <header className={`print-hidden pointer-events-none mx-auto w-full max-w-[1440px] px-3 sm:px-6 ${inline ? "relative py-2.5 sm:py-3" : "fixed inset-x-0 top-2.5 z-50 sm:top-3"}`}>
        <div className="pointer-events-none flex items-center justify-between">
          <Link href="/" aria-label="CodeSkill home" className={logoPill}>
            <BrandLogo className={logoWidth} />
          </Link>
          <div className="flex shrink-0 items-center gap-2">
            <ThemeToggle className="pointer-events-auto size-11! shrink-0 bg-card! shadow-sm hover:bg-muted!" />
            <Dialog.Trigger aria-label="Menu" className={menuButton}>
              <Menu aria-hidden="true" className="size-5" />
            </Dialog.Trigger>
          </div>
        </div>
      </header>

      <Dialog.Portal>
        <Dialog.Popup className="print-hidden fixed inset-0 z-[60] overflow-y-auto overscroll-contain bg-background text-foreground outline-none transition-[opacity,transform] duration-250 ease-out data-[starting-style]:-translate-y-4 data-[starting-style]:opacity-0 data-[ending-style]:-translate-y-2 data-[ending-style]:opacity-0 motion-reduce:transition-none">
          <div className="mx-auto flex min-h-full max-w-[1440px] flex-col px-3 pt-2.5 sm:px-6 sm:pt-3">
            <div className="pointer-events-none sticky top-2.5 z-10 flex shrink-0 items-center justify-between sm:top-3">
              <Link href="/" aria-label="CodeSkill home" onClick={closeMenu} className={logoPill}>
                <BrandLogo className={logoWidth} />
              </Link>
              <Dialog.Close aria-label="Close" className={menuButton}>
                <X aria-hidden="true" className="size-5" />
              </Dialog.Close>
            </div>

            <div className="mx-auto w-full max-w-6xl px-2 pb-10 pt-9 sm:px-4 sm:pt-14 lg:pt-20">
              <Dialog.Title className="mb-6 text-3xl font-bold tracking-tight sm:mb-8 sm:text-5xl">Navigation</Dialog.Title>
              <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_18rem] lg:gap-10">
                <nav aria-label="Platform" className="grid content-start gap-2.5 sm:grid-cols-2 sm:gap-3">
                  {navigation.map(({ name, href, icon: Icon }) => {
                    const active = activeLink?.href === href;
                    return (
                      <Link key={href} href={href} onClick={closeMenu} aria-current={active ? "page" : undefined}
                        className="group flex min-h-16 items-center gap-3 rounded-xl border border-border bg-card px-3 py-3 text-base font-semibold transition-colors hover:border-primary/50 hover:bg-muted focus-visible:outline-2 focus-visible:outline-primary aria-[current=page]:border-primary/45 aria-[current=page]:bg-primary/5 sm:min-h-24 sm:gap-4 sm:px-4 sm:text-lg">
                        <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-primary/10 text-primary sm:size-11">
                          <Icon aria-hidden="true" className="size-5" />
                        </span>
                        <span className="min-w-0 flex-1">{name}</span>
                        <ArrowRight aria-hidden="true" className="size-4 shrink-0 text-muted-foreground transition-transform group-hover:translate-x-0.5 motion-reduce:transition-none" />
                      </Link>
                    );
                  })}
                </nav>

                <section aria-labelledby="nav-account-heading" className="h-fit rounded-xl border border-border bg-card p-4 sm:p-5">
                  <h3 id="nav-account-heading" className="mb-3 text-base font-semibold">Account</h3>
                  {portalMenu && (
                    <button type="button"
                      className={`${accountAction} ${portalMenu.hideAt === "md" ? "md:hidden" : "lg:hidden"}`}
                      onClick={() => { closeMenu(); portalMenu.open(); }}
                    >
                      <LayoutDashboard aria-hidden="true" /> Open portal navigation
                    </button>
                  )}
                  {user ? (
                    <div className="grid gap-1">
                      <div className="mb-1 break-words px-3 text-sm text-muted-foreground">
                        <p>{user.name?.trim() || (user.isAdmin ? "Administrator" : user.email || "Account")}</p>
                        {isPortal && <p>{user.email || "Email unavailable"}</p>}
                        {isPortal && user.role && <p>{user.role}</p>}
                      </div>
                      {user.isAdmin && <Link href="/admin/dashboard" onClick={closeMenu} className={accountAction}><ShieldCheck aria-hidden="true" /> Admin Portal</Link>}
                      {isTeacher && <Link href="/teacher/dashboard" onClick={closeMenu} className={accountAction}><Presentation aria-hidden="true" /> Teacher Portal</Link>}
                      <Link href="/profile" onClick={closeMenu} className={accountAction}><User aria-hidden="true" /> Profile Settings</Link>
                      <button type="button" onClick={() => { closeMenu(); logout(); router.push(signOutPath); }} className={accountAction}>
                        <LogOut aria-hidden="true" /> Sign Out
                      </button>
                    </div>
                  ) : (
                    <div className="grid gap-2">
                      <Link href="/login" onClick={closeMenu} className="flex min-h-11 items-center justify-between gap-2 rounded-xl bg-foreground px-3 text-sm font-semibold text-background hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary">
                        Get Started <ArrowRight aria-hidden="true" className="size-4" />
                      </Link>
                      <Link href="/login" onClick={closeMenu} className={accountAction}>Log In</Link>
                    </div>
                  )}
                </section>
              </div>
            </div>
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export default Navbar;
