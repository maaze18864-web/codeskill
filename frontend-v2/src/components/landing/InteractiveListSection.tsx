import { ChartNoAxesCombined, ClipboardList, ShieldCheck, Users } from "lucide-react";
import { PhotoCards } from "./PhotoCards";

const workflows = [
  {
    title: "Enroll a class",
    description: "Import a student roster and manage access in one place.",
    href: "/admin/students/import",
    photo: "/images/evaluation/classroom.webp",
    icon: Users,
  },
  {
    title: "Deliver an assessment",
    description: "Choose questions, set the exam window, and configure proctoring.",
    href: "/admin/assessments/create",
    photo: "/images/evaluation/library.webp",
    icon: ShieldCheck,
  },
  {
    title: "Review each attempt",
    description: "Open an assessment to review submissions, scores, and feedback.",
    href: "/admin/assessments",
    photo: "/images/evaluation/study.webp",
    icon: ClipboardList,
  },
  {
    title: "Compare classes",
    description: "Use performance analytics to see where students need support.",
    href: "/admin/analytics",
    photo: "/images/evaluation/notes.webp",
    icon: ChartNoAxesCombined,
  },
];

export function InteractiveListSection() {
  return (
    <section id="evaluation-platform" aria-labelledby="evaluation-title" className="scroll-mt-20 border-y border-border px-4 py-16 sm:px-6 lg:py-20">
      <div className="mx-auto max-w-7xl">
        <h2 id="evaluation-title" className="mb-8 text-foreground">
          Engineered For High-Stakes Evaluation
        </h2>

        <PhotoCards cards={workflows} />
      </div>
    </section>
  );
}

export default InteractiveListSection;
