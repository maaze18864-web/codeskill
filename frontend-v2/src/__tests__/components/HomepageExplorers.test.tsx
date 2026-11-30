import "@testing-library/jest-dom";
import { render, screen } from "@testing-library/react";
import { InstitutionalSection } from "@/components/landing/InstitutionalSection";
import { InteractiveListSection } from "@/components/landing/InteractiveListSection";

it("shows the original classroom features together", () => {
  render(<InstitutionalSection />);
  expect(screen.getAllByRole("heading", { level: 3 })).toHaveLength(8);
  expect(screen.getByRole("heading", { name: "Student Management" })).toBeInTheDocument();
  for (const [name, href] of [
    ["Student Management", "/admin/students"],
    ["Batch Management", "/campus/batches"],
    ["Assessment Creation", "/admin/assessments/create"],
    ["Performance Analytics", "/admin/analytics"],
    ["Campus Leaderboards", "/leaderboard"],
    ["Detailed Reports", "/admin/assessments"],
    ["Candidate Evaluation", "/admin/placements"],
    ["Enterprise Multi-Tenancy", "/campus"],
  ]) {
    expect(screen.getByRole("link", { name })).toHaveAttribute("href", href);
  }
  expect(screen.getByRole("link", { name: "Explore Assessments" })).toHaveAttribute("href", "/assessments");
});

it("shows four evaluation workflows with links to the relevant tools", () => {
  render(<InteractiveListSection />);
  expect(screen.getByRole("heading", { name: "Engineered For High-Stakes Evaluation" })).toBeInTheDocument();
  expect(screen.getAllByRole("listitem")).toHaveLength(4);
  for (const [name, href] of [
    ["Enroll a class", "/admin/students/import"],
    ["Deliver an assessment", "/admin/assessments/create"],
    ["Review each attempt", "/admin/assessments"],
    ["Compare classes", "/admin/analytics"],
  ]) {
    expect(screen.getByRole("link", { name })).toHaveAttribute("href", href);
  }
  expect(screen.queryByRole("table")).not.toBeInTheDocument();
});
