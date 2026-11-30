import React from "react";
import "@testing-library/jest-dom";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import AdminLayout from "@/app/admin/layout";
import { useAuth } from "@/context/AuthContext";
import { usePathname } from "next/navigation";

const mockPush = jest.fn();
const mockReplace = jest.fn();
const mockLogout = jest.fn();
const mockUpdateUser = jest.fn();
const mockRouter = { push: mockPush, replace: mockReplace };

jest.mock("next/navigation", () => ({
  useRouter: () => mockRouter,
  usePathname: jest.fn(() => "/admin/dashboard"),
}));
jest.mock("@/context/AuthContext", () => ({ useAuth: jest.fn() }));
jest.mock("@/config/api", () => ({ authAPI: { getMe: jest.fn() } }));
jest.mock("@/components/admin/AdminSidebar", () => ({ AdminSidebar: () => <aside>Admin navigation</aside> }));
jest.mock("@/components/admin/AdminLogo", () => ({ AdminLogo: () => <span>CodeSkill logo</span> }));
jest.mock("@/components/ThemeToggle", () => ({ ThemeToggle: () => <button type="button">Theme</button> }));

const admin = { _id: "admin-1", name: "Ananya Rao Operations", email: "ananya@example.edu", role: "super_admin", isAdmin: true };

beforeEach(() => {
  jest.clearAllMocks();
  localStorage.clear();
  jest.mocked(usePathname).mockReturnValue("/admin/dashboard");
  jest.mocked(useAuth).mockReturnValue({
    user: admin,
    loading: false,
    logout: mockLogout,
    updateUserLocal: mockUpdateUser,
  } as ReturnType<typeof useAuth>);
});

async function openNavigation() {
  render(<AdminLayout><h1>Admin content</h1></AdminLayout>);
  const trigger = await screen.findByRole("button", { name: "Menu" });
  expect(trigger).toHaveAttribute("aria-haspopup", "dialog");
  fireEvent.click(trigger);
  return { trigger, dialog: await screen.findByRole("dialog", { name: "Navigation" }) };
}

it("uses the shared navbar and shows the signed-in admin's account details", async () => {
  const { trigger, dialog } = await openNavigation();
  expect(trigger).toHaveAttribute("aria-expanded", "true");
  expect(within(dialog).getByText(admin.name, { exact: true })).toBeInTheDocument();
  expect(within(dialog).getByText(admin.email, { exact: true })).toBeInTheDocument();
  expect(within(dialog).getByText(admin.role, { exact: true })).toBeInTheDocument();
  expect(within(dialog).getByRole("link", { name: "Profile Settings" })).toHaveAttribute("href", "/profile");
  expect(mockLogout).not.toHaveBeenCalled();
});

it("signs out to the admin login", async () => {
  const { dialog } = await openNavigation();
  fireEvent.click(within(dialog).getByRole("button", { name: "Sign Out" }));
  expect(mockLogout).toHaveBeenCalledTimes(1);
  expect(mockPush).toHaveBeenCalledWith("/admin/login");
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
});

it("closes with Escape and returns focus to the shared menu button", async () => {
  const { trigger, dialog } = await openNavigation();
  fireEvent.keyDown(within(dialog).getByRole("button", { name: "Close" }), { key: "Escape" });
  await waitFor(() => expect(trigger).toHaveFocus());
  expect(trigger).toHaveAttribute("aria-expanded", "false");
});

it("uses neutral fallbacks for missing account details", async () => {
  jest.mocked(useAuth).mockReturnValue({ user: { ...admin, name: "", email: "" }, loading: false, logout: mockLogout, updateUserLocal: mockUpdateUser } as ReturnType<typeof useAuth>);
  const { dialog } = await openNavigation();
  expect(within(dialog).getByText("Administrator", { exact: true })).toBeInTheDocument();
  expect(within(dialog).getByText("Email unavailable", { exact: true })).toBeInTheDocument();
});
