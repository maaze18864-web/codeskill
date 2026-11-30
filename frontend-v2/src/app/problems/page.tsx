"use client";

import { Search, Filter, ArrowUpRight, CheckCircle2, CircleDot } from "lucide-react";
import { Button } from "@/components/ui/button";
import Link from "next/link";
import { Suspense, useState, useEffect } from "react";
import { useSearchParams } from "next/navigation";
import { problemsAPI } from "@/config/api";
import { Spinner } from "@/components/ui/spinner";
import PracticePet from "@/components/pet/PracticePet";
import { parsePublicProblemList, type PublicProblemList } from "@/lib/public-problems";
import { PROBLEM_TOPICS, resolveProblemTopic } from "@/lib/problem-topics";

import { useProblemProgress } from "@/hooks/useProblemProgress";
import { ProblemProgressMark } from "@/components/problems/ProblemProgressMark";

import styles from "./Problems.module.css";

const ITEMS_PER_PAGE = 20;

export default function ProblemsPage() {
  return (
    <Suspense fallback={<div role="status" aria-label="Loading problems"><Spinner /></div>}>
      <ProblemsCatalog />
    </Suspense>
  );
}

function ProblemsCatalog() {
  const searchParams = useSearchParams();
  const [search, setSearch] = useState("");
  const activeCategory = resolveProblemTopic(searchParams?.get("category"));
  const [difficulty, setDifficulty] = useState("All");
  const [showFilters, setShowFilters] = useState(false);
  const [pagination, setPagination] = useState({ category: activeCategory, page: 1 });
  const currentPage = pagination.category === activeCategory ? pagination.page : 1;
  const setCurrentPage = (page: number | ((previous: number) => number)) => {
    setPagination(previous => ({
      category: activeCategory,
      page: typeof page === "number" ? page : page(previous.category === activeCategory ? previous.page : 1),
    }));
  };
  const [retry, setRetry] = useState(0);
  const [debouncedSearch, setDebouncedSearch] = useState("");
  const [result, setResult] = useState<{ key: string; data: PublicProblemList; error: string | null } | null>(null);
  const requestKey = JSON.stringify([currentPage, debouncedSearch, activeCategory, difficulty, retry]);
  const loading = result?.key !== requestKey;
  const error = loading ? null : result?.error;
  const problems = result?.data.problems ?? [];
  const totalPages = result?.data.totalPages ?? 1;
  const totalItems = result?.data.total ?? 0;

  useEffect(() => {
    const query = search.trim();
    if (query === debouncedSearch) return;
    const timer = setTimeout(() => {
      setDebouncedSearch(query);
      setPagination(previous => ({ ...previous, page: 1 }));
    }, 300);
    return () => clearTimeout(timer);
  }, [search, debouncedSearch]);

  useEffect(() => {
    const controller = new AbortController();
    const request = difficulty === "All"
      ? problemsAPI.getAll(currentPage, ITEMS_PER_PAGE, debouncedSearch, activeCategory, controller.signal)
      : problemsAPI.getAll(currentPage, ITEMS_PER_PAGE, debouncedSearch, activeCategory, controller.signal, difficulty);
    request
      .then(response => {
        if (controller.signal.aborted) return;
        const data = parsePublicProblemList(response.data, ITEMS_PER_PAGE);
        setResult({ key: requestKey, data, error: null });
      })
      .catch(() => {
        if (controller.signal.aborted) return;
        setResult({ key: requestKey, data: { problems: [], total: 0, totalPages: 1 }, error: "Problems could not be loaded. Please try again." });
      });
    return () => controller.abort();
  }, [currentPage, debouncedSearch, activeCategory, difficulty, requestKey]);

  const selectCategory = (category: typeof activeCategory) => {
    if (category === activeCategory) {
      setCurrentPage(1);
      return;
    }
    const url = new URL(window.location.href);
    if (category === PROBLEM_TOPICS[0]) url.searchParams.delete("category");
    else url.searchParams.set("category", category);
    setPagination({ category, page: 1 });
    window.history.pushState(null, "", url);
  };

  const filtered = problems;
  const progress = useProblemProgress(problems.map(problem => problem.id));

  const getPageNumbers = () => {
    const pages = [];
    if (totalPages <= 7) {
      for (let i = 1; i <= totalPages; i++) pages.push(i);
    } else {
      if (currentPage <= 4) {
        pages.push(1, 2, 3, 4, 5, '...', totalPages);
      } else if (currentPage >= totalPages - 3) {
        pages.push(1, '...', totalPages - 4, totalPages - 3, totalPages - 2, totalPages - 1, totalPages);
      } else {
        pages.push(1, '...', currentPage - 1, currentPage, currentPage + 1, '...', totalPages);
      }
    }
    return pages;
  };


  return (
    <main className={styles.page}>
      <div className={styles.container}>
        <header className={styles.header}>
          <div>
            <h1>Problems</h1>
          </div>
        </header>

        <div className={styles.tools}>
          <div className={styles.search}>
            <Search size={17} aria-hidden="true" />
            <input type="search" aria-label="Search problems" placeholder="Search problems…" value={search} onChange={event => setSearch(event.target.value)} />
          </div>
          <div className={styles.filterControl}>
            <button
              type="button"
              className={styles.filterButton}
              aria-expanded={showFilters}
              aria-controls="problem-filters"
              onClick={() => setShowFilters(open => !open)}
            >
              <Filter size={16} aria-hidden="true" />
              Filters{difficulty !== "All" ? ` · ${difficulty}` : ""}
            </button>
            {showFilters && (
              <div id="problem-filters" className={styles.filterPopover}>
                <label htmlFor="problem-difficulty">Difficulty</label>
                <select id="problem-difficulty" value={difficulty} onChange={event => { setDifficulty(event.target.value); setCurrentPage(1); }}>
                  <option value="All">All difficulties</option>
                  <option value="Easy">Easy</option>
                  <option value="Medium">Medium</option>
                  <option value="Hard">Hard</option>
                </select>
                {difficulty !== "All" && <button type="button" onClick={() => { setDifficulty("All"); setCurrentPage(1); }}>Clear filter</button>}
              </div>
            )}
          </div>
        </div>

        <nav className={styles.topics} aria-label="Problem topics">
          {PROBLEM_TOPICS.map(category => (
            <button type="button" key={category} aria-pressed={activeCategory === category} onClick={() => selectCategory(category)}>
              {category}
            </button>
          ))}
        </nav>

        <section className={styles.catalog} aria-label="Problem catalog">
          <div className={styles.tableScroll}>
            <table className={styles.table} aria-busy={loading}>
              <colgroup><col className={styles.statusColumn}/><col className={styles.serialColumn}/><col/><col className={styles.difficultyColumn}/><col className={styles.categoryColumn}/><col className={styles.acceptanceColumn}/></colgroup>
              <thead>
                <tr>
                  <th className={styles.statusCell} scope="col">Status</th>
                  <th className={styles.serialCell} scope="col">No.</th>
                  <th scope="col">Title</th>
                  <th scope="col">Difficulty</th>
                  <th scope="col">Category</th>
                  <th className={styles.acceptanceCell} scope="col">Acceptance</th>
                </tr>
              </thead>
              <tbody>
                {loading ? (
                  <tr><td colSpan={6} className={styles.stateCell}><span role="status" aria-label="Loading problems"><Spinner className="w-5 h-5 animate-spin mx-auto" /></span></td></tr>
                ) : error ? (
                  <tr><td colSpan={6} className={styles.stateCell}>
                    <p role="alert">{error}</p>
                    <Button variant="outline" size="sm" onClick={() => setRetry(value => value + 1)}>Try again</Button>
                  </td></tr>
                ) : filtered.length === 0 ? (
                  <tr><td colSpan={6} className={styles.stateCell}>
                    <strong>No problems found matching your criteria.</strong>
                    <p>Try another topic, difficulty, or search.</p>
                  </td></tr>
                ) : filtered.map((problem, index) => (
                  <tr key={problem.id}>
                    <td className={styles.statusCell}><ProblemProgressMark status={progress[problem.id]} className="w-5 h-5 mx-auto" /></td>
                    <td className={styles.serialCell}>{String((currentPage - 1) * ITEMS_PER_PAGE + index + 1).padStart(2, "0")}</td>
                    <td>
                      <div className={styles.problemTitle}>
                        {problem.slug ? <Link href={`/problems/${encodeURIComponent(problem.slug)}`}>
                          <span>{problem.title}</span><ArrowUpRight size={14} aria-hidden="true" />
                        </Link> : <span>{problem.title}</span>}
                      </div>
                    </td>
                    <td><span className={`${styles.difficulty} ${styles[problem.difficulty.toLowerCase()] || ""}`}><i aria-hidden="true" />{problem.difficulty}</span></td>
                    <td><span className={styles.category}>{problem.categories[0] || "General"}</span></td>
                    <td className={styles.acceptanceCell}><span className={styles.rate}>{problem.stats.acceptanceRate}%</span></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <footer className={styles.catalogFooter}>
            <div className={styles.legend} aria-label="Problem status legend">
              <span><CheckCircle2 size={14} className={styles.solvedIcon} aria-hidden="true"/> Solved</span>
              <span><CircleDot size={14} className={styles.attemptedIcon} aria-hidden="true"/> Attempted</span>
            </div>
            {!error && !loading && <div className={styles.pagination}>
              <p>{totalItems === 0 ? "0 problems" : <><span>{(currentPage - 1) * ITEMS_PER_PAGE + 1}–{Math.min(currentPage * ITEMS_PER_PAGE, totalItems)}</span> of <span>{totalItems}</span> problems</>}</p>
              {totalPages > 1 && <div className={styles.pageButtons}>
                <Button variant="outline" size="sm" onClick={() => setCurrentPage(value => Math.max(1, value - 1))} disabled={currentPage === 1 || loading}>Previous</Button>
                {getPageNumbers().map((pageNumber, index) => pageNumber === "..." ? <span key={`gap-${index}`}>…</span> :
                  <Button key={`${pageNumber}-${index}`} variant={currentPage === pageNumber ? "default" : "outline"} size="sm" aria-current={currentPage === pageNumber ? "page" : undefined} onClick={() => setCurrentPage(pageNumber as number)} disabled={loading}>{pageNumber}</Button>)}
                <Button variant="outline" size="sm" onClick={() => setCurrentPage(value => Math.min(totalPages, value + 1))} disabled={currentPage === totalPages || loading}>Next</Button>
              </div>}
            </div>}
          </footer>
        </section>
      </div>
      <PracticePet />
    </main>
  );
}
