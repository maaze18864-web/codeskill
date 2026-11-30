import "@testing-library/jest-dom";

import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { usePathname } from "next/navigation";
import { Navbar } from "@/components/Navbar";
import { useAuth } from "@/context/AuthContext";

jest.mock("next/navigation", () => ({
  usePathname: jest.fn(),
  useRouter: () => ({ push: jest.fn() }),
}));

jest.mock("@/context/AuthContext", () => ({ useAuth: jest.fn() }));

jest.mock("@/components/ThemeToggle", () => ({
  ThemeToggle: () => <button type="button">Switch theme</button>,
}));

function openMenu() {
  fireEvent.click(screen.getByRole("button", { name: "Menu" }));
  return screen.getByRole("dialog", { name: "Navigation" });
}

describe("Navbar", () => {
  beforeEach(() => {
    jest.mocked(usePathname).mockReturnValue("/");
    jest.mocked(useAuth).mockReturnValue({
      user: null,
      logout: jest.fn(),
    } as ReturnType<typeof useAuth>);
  });

  it("shows the original branding and opens every navigation destination in one menu", () => {
    render(<Navbar />);
    expect(screen.getByRole("link", { name: "CodeSkill home" })).toHaveAttribute("href", "/");
    expect(screen.getByRole("img", { name: "Chandigarh University CodeSkill" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Problems" })).not.toBeInTheDocument();

    expect(screen.getByRole("button", { name: "Switch theme" })).toBeInTheDocument();

    const menu = within(openMenu());
    const links = within(menu.getByRole("navigation", { name: "Platform" }));
    for (const [name, href] of [
      ["Learning", "/learning"],
      ["Problems", "/problems"],
      ["Assessments", "/assessments"],
      ["Placements", "/placements"],
      ["Contests", "/contests"],
      ["Contests Leaderboard", "/contests/leaderboard"],
      ["Leaderboard", "/leaderboard"],
      ["Dashboard", "/dashboard"],
    ]) {
      expect(links.getByRole("link", { name })).toHaveAttribute("href", href);
    }
    expect(menu.getByRole("link", { name: "Log In" })).toHaveAttribute("href", "/login");
    expect(menu.getByRole("link", { name: "Get Started" })).toHaveAttribute("href", "/login");
    expect(menu.queryByText("Appearance")).not.toBeInTheDocument();
    expect(menu.queryByRole("button", { name: "Switch theme" })).not.toBeInTheDocument();
  });

  it("highlights the most specific route and closes when a link is selected", async () => {
    jest.mocked(usePathname).mockReturnValue("/contests/leaderboard");
    render(<Navbar />);
    const menu = within(openMenu());
    expect(menu.getByRole("link", { name: "Contests" })).not.toHaveAttribute("aria-current");
    expect(menu.getByRole("link", { name: "Contests Leaderboard" })).toHaveAttribute("aria-current", "page");
    const problemLink = menu.getByRole("link", { name: "Problems" });
    problemLink.addEventListener("click", (event) => event.preventDefault(), { once: true });
    fireEvent.click(problemLink);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("closes with Escape and returns focus to the trigger", async () => {
    render(<Navbar />);
    const trigger = screen.getByRole("button", { name: "Menu" });
    trigger.focus();
    const dialog = openMenu();
    fireEvent.keyDown(within(dialog).getByRole("button", { name: "Close" }), { key: "Escape" });
    await waitFor(() => expect(trigger).toHaveFocus());
    expect(trigger).toHaveAttribute("aria-expanded", "false");
  });

  it("preserves the admin assessment preview navigation", () => {
    jest.mocked(usePathname).mockReturnValue("/admin/assessments/preview");
    const { rerender } = render(<Navbar />);
    expect(screen.queryByRole("button", { name: "Menu" })).not.toBeInTheDocument();

    rerender(<Navbar assessmentPreview />);
    expect(within(openMenu()).getByRole("link", { name: "Assessments" }))
      .toHaveAttribute("href", "/admin/assessments");
  });

  it("hides navigation on LockDown pages", () => {
    jest.mocked(usePathname).mockReturnValue("/lockdown-diagnostics");
    render(<Navbar />);
    expect(screen.queryByRole("button", { name: "Menu" })).not.toBeInTheDocument();
  });

  it.each(["/login", "/register", "/admin/login", "/assessments", "/contests"])(
    "shows the same logo, theme switch, and menu on %s",
    (pathname) => {
      jest.mocked(usePathname).mockReturnValue(pathname);
      render(<Navbar />);
      expect(screen.getByRole("link", { name: "CodeSkill home" })).toHaveAttribute("href", "/");
      expect(screen.getByRole("button", { name: "Switch theme" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Menu" })).toBeInTheDocument();
    },
  );

  it.each(["/assessments/test/take", "/contests/test/attempt", "/lockdown-system-check"])(
    "keeps platform navigation out of %s",
    (pathname) => {
      jest.mocked(usePathname).mockReturnValue(pathname);
      render(<Navbar inline />);
      expect(screen.queryByRole("button", { name: "Menu" })).not.toBeInTheDocument();
    },
  );

  it("lets a portal mount one shared navbar with a shortcut to its sidebar", async () => {
    jest.mocked(usePathname).mockReturnValue("/campus/batches");
    const open = jest.fn();
    const { rerender } = render(<Navbar />);
    expect(screen.queryByRole("button", { name: "Menu" })).not.toBeInTheDocument();
    rerender(<Navbar inline portalMenu={{ open, hideAt: "lg" }} />);
    fireEvent.click(within(openMenu()).getByRole("button", { name: "Open portal navigation" }));
    expect(open).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("keeps signed-in navigation and role-specific portals inside the menu", () => {
    jest.mocked(useAuth).mockReturnValue({
      user: { name: "Test User", isAdmin: true, isTeacher: true },
      logout: jest.fn(),
    } as ReturnType<typeof useAuth>);
    render(<Navbar />);
    const menu = within(openMenu());
    expect(menu.getByRole("link", { name: "Admin Portal" })).toHaveAttribute("href", "/admin/dashboard");
    expect(menu.getByRole("link", { name: "Teacher Portal" })).toHaveAttribute("href", "/teacher/dashboard");
    expect(menu.getByRole("link", { name: "Profile Settings" })).toHaveAttribute("href", "/profile");
    expect(menu.getByRole("button", { name: "Sign Out" })).toBeInTheDocument();
    expect(menu.queryByRole("link", { name: "Log In" })).not.toBeInTheDocument();
  });
});
