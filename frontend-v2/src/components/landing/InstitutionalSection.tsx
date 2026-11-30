import Link from "next/link";
import {
  Building2,
  Users2,
  Layers,
  FileCheck2,
  BarChart3,
  Trophy,
  FileSpreadsheet,
  UserCheck,
  ArrowRight,
} from "lucide-react";
import { PhotoCards } from "./PhotoCards";

const INSTITUTION_FEATURES = [
  {
    icon: Users2,
    title: "Student Management",
    description: "Import rosters, manage student access, and issue sign-in credentials.",
    href: "/admin/students",
    photo: "/images/classroom/students.webp",
  },
  {
    icon: Layers,
    title: "Batch Management",
    description: "Organize students by academic year, section, or training cohort.",
    href: "/campus/batches",
    photo: "/images/classroom/batches.webp",
  },
  {
    icon: FileCheck2,
    title: "Assessment Creation",
    description: "Choose questions, set exam windows, and configure proctoring.",
    href: "/admin/assessments/create",
    photo: "/images/classroom/assessments.webp",
  },
  {
    icon: BarChart3,
    title: "Performance Analytics",
    description: "Review assessment performance and identify where students need support.",
    href: "/admin/analytics",
    photo: "/images/classroom/analytics.webp",
  },
  {
    icon: Trophy,
    title: "Campus Leaderboards",
    description: "Explore coding standings and compare progress across campus.",
    href: "/leaderboard",
    photo: "/images/classroom/leaderboards.webp",
  },
  {
    icon: FileSpreadsheet,
    title: "Detailed Reports",
    description: "Open an assessment to review attempts and export results.",
    href: "/admin/assessments",
    photo: "/images/classroom/reports.webp",
  },
  {
    icon: UserCheck,
    title: "Candidate Evaluation",
    description: "Open the placements workspace to manage campus hiring.",
    href: "/admin/placements",
    photo: "/images/classroom/candidates.webp",
  },
  {
    icon: Building2,
    title: "Enterprise Multi-Tenancy",
    description: "Open the campus portal to manage batches and institutional access.",
    href: "/campus",
    photo: "/images/classroom/campus.webp",
  },
];

export function InstitutionalSection() {
  return (
    <section id="campus-workflows" aria-labelledby="classroom-title" className="w-full py-20 px-4 sm:px-6 md:px-8 border-b border-border/70 bg-muted/20 text-foreground">
      <div className="max-w-7xl mx-auto space-y-9">

        {/* Section Header */}
        <div className="text-center mx-auto space-y-3">
          <h2 id="classroom-title" className="text-foreground">
            Built for classrooms, assessments, and hiring.
          </h2>
          <p className="mx-auto max-w-2xl text-sm sm:text-base text-muted-foreground leading-relaxed">
            Empower educators, departmental lab coordinators, and placement cells with a standardized platform built for massive-scale student evaluation.
          </p>
        </div>

        <PhotoCards cards={INSTITUTION_FEATURES} />

        {/* CTA Bar */}
        <div className="text-center pt-4">
          <Link
            href="/assessments"
            className="inline-flex items-center justify-center gap-2 h-11 px-7 rounded-lg bg-white hover:bg-neutral-100 text-black font-bold text-sm transition-all shadow-sm hover:scale-[1.02] active:scale-[0.98]"
          >
            <span>Explore Assessments</span>
            <ArrowRight className="w-4 h-4" />
          </Link>
        </div>

      </div>
    </section>
  );
}
