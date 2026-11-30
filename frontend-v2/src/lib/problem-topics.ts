export const CORE_PROBLEM_TOPICS = [
  "Arrays & Strings",
  "Hash Maps & Sets",
  "Linked Lists",
  "Stacks & Queues",
  "Trees & Tries",
  "Graphs",
  "Dynamic Programming",
  "Algorithms",
] as const;

export const PROBLEM_TOPICS = [
  "All Topics",
  ...CORE_PROBLEM_TOPICS,
  "Arrays",
  "Strings",
  "Trees",
  "Math",
] as const;

export function resolveProblemTopic(category: string | null | undefined) {
  return PROBLEM_TOPICS.find(topic => topic.toLowerCase() === category?.trim().toLowerCase()) ?? PROBLEM_TOPICS[0];
}
