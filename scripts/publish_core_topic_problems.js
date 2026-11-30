const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const problems = require('./core_topic_problems');

const starterCode = {
  python: 'import sys\n\n# Read input from sys.stdin and print the requested result.\n',
  javascript: "const fs = require('node:fs');\nconst input = fs.readFileSync(0, 'utf8');\n\n// Parse the input and print the requested result.\n",
  cpp: '#include <iostream>\n\nint main() {\n    std::ios::sync_with_stdio(false);\n    std::cin.tie(nullptr);\n    // Read input and print the requested result.\n}\n',
  java: 'public class Main {\n    public static void main(String[] args) {\n        // Read input from System.in and print the requested result.\n    }\n}\n',
};

function payloadFor(problem) {
  const samples = problem.samples.map(([input, output, explanation]) => ({ input, output, explanation }));
  return {
    metadata: {
      title: problem.title,
      slug: problem.slug,
      difficulty: problem.difficulty,
      categories: problem.categories,
      tags: problem.tags,
    },
    statement: {
      description: problem.description,
      inputFormat: problem.input,
      outputFormat: problem.output,
      constraints: problem.constraints,
    },
    languages: Object.keys(starterCode),
    defaultLanguage: 'python',
    starterCode,
    referenceSolution: { python: problem.solution },
    execution: { timeLimit: 3000, memoryLimit: 256, executionMode: 'standard' },
    sampleExamples: samples,
    testCases: {
      cases: [
        ...samples.map(sample => ({ ...sample, isHidden: false, weight: 1 })),
        ...problem.hidden.map(([input, output]) => ({ input, output, isHidden: true, weight: 1 })),
      ],
    },
    publishing: { visibility: 'Draft' },
  };
}

function verifyFixtures() {
  const usedSlugs = new Set();
  const coveredTopics = new Set();
  let caseCount = 0;
  for (const problem of problems) {
    assert(!usedSlugs.has(problem.slug), `Duplicate slug ${problem.slug}`);
    assert(!coveredTopics.has(problem.categories[0]), `Duplicate core topic ${problem.categories[0]}`);
    usedSlugs.add(problem.slug);
    coveredTopics.add(problem.categories[0]);
    const testCases = payloadFor(problem).testCases.cases;
    for (const [index, testCase] of testCases.entries()) {
      const run = spawnSync('python3', ['-c', problem.solution], {
        input: testCase.input,
        encoding: 'utf8',
        timeout: 5000,
      });
      assert.equal(run.status, 0, `${problem.slug} case ${index + 1} failed to execute`);
      assert.equal(run.stdout.trim(), testCase.output, `${problem.slug} case ${index + 1} output differs`);
      caseCount += 1;
    }
  }
  console.log(`Verified ${caseCount} sample and hidden cases across ${problems.length} problems.`);
}

async function publishProblems() {
  const origin = new URL(process.env.CODESKILL_CONTENT_ORIGIN || '');
  const token = process.env.CODESKILL_CONTENT_TOKEN;
  const local = ['localhost', '127.0.0.1', '[::1]'].includes(origin.hostname);
  if (!token || origin.username || origin.password || (origin.protocol !== 'https:' && !local)) {
    throw new Error('Set CODESKILL_CONTENT_TOKEN and an HTTPS or loopback CODESKILL_CONTENT_ORIGIN.');
  }

  async function request(path, { method = 'GET', body, admin = true } = {}) {
    const headers = { Accept: 'application/json' };
    if (admin) headers.Authorization = `Bearer ${token}`;
    if (body) headers['Content-Type'] = 'application/json';
    const response = await fetch(new URL(`/api${path}`, origin), {
      method,
      headers,
      body: body && JSON.stringify(body),
      signal: AbortSignal.timeout(20000),
      redirect: 'error',
    });
    if (!response.ok) {
      const problem = await response.json().catch(() => undefined);
      const message = typeof problem?.message === 'string' ? ` — ${problem.message.slice(0, 160)}` : '';
      throw new Error(`${method} ${path} returned HTTP ${response.status}${message}`);
    }
    return response.json();
  }

  // Resolve every slug before writing. Existing problems may only be reused when
  // their complete authored content matches this import, including hidden cases.
  const prepared = [];
  for (const problem of problems) {
    const payload = payloadFor(problem);
    const list = await request(`/admin/problems?limit=20&search=${encodeURIComponent(problem.slug)}`);
    const rows = list.problems ?? list.data;
    assert(Array.isArray(rows), 'Unexpected admin problem list response');
    const found = rows.find(row => row.slug === problem.slug);
    const existing = found && await request(`/admin/problems/${found.id ?? found._id}`);
    const entry = existing && (existing.problem ?? existing.data ?? existing);
    if (entry) verifyStoredProblem(entry, payload);
    prepared.push({ problem, payload, entry });
  }

  for (const record of prepared) {
    if (!record.entry) {
      const result = await request('/admin/problems', { method: 'POST', body: record.payload });
      record.entry = result.problem ?? result.data ?? result;
      verifyStoredProblem(record.entry, record.payload);
    }
  }

  for (const { problem, entry } of prepared) {
    if (!['published', 'public'].includes(entry.visibility.toLowerCase())) {
      await request(`/admin/problems/${entry.id ?? entry._id}`, {
        method: 'PUT',
        body: { publishing: { visibility: 'Published' } },
      });
    }
    const detail = await request(`/problems/${problem.slug}`, { admin: false });
    const visible = detail.data ?? detail;
    assert.equal(visible.title, problem.title);
    assert.deepEqual(visible.statement.samples.map(({ input, output }) => [input, output]),
      problem.samples.map(([input, output]) => [input, output]));
    assert.equal(visible.testCases.cases.length, problem.samples.length);
    assert(!visible.testCases.cases.some(testCase => testCase.isHidden));
    assert.equal(visible.config.referenceSolution, undefined);
    const query = new URLSearchParams({ category: problem.categories[0], search: problem.slug, limit: '20' });
    const catalog = await request(`/problems?${query}`, { admin: false });
    assert(catalog.data.some(row => row.slug === problem.slug), `${problem.slug} missing from its topic`);
    console.log(`${problem.categories[0]} | ${new URL(`/problems/${problem.slug}`, origin)}`);
  }
}

function verifyStoredProblem(entry, payload) {
  const slug = payload.metadata.slug;
  assert.equal(entry.slug, slug);
  assert(['draft', 'published', 'public'].includes(entry.visibility?.toLowerCase()), `Unexpected visibility for ${slug}`);
  for (const key of ['title', 'difficulty', 'categories', 'tags']) {
    assert.deepEqual(entry[key], payload.metadata[key], `${slug} has different ${key}`);
  }
  for (const key of ['description', 'inputFormat', 'outputFormat', 'constraints']) {
    assert.equal(entry.statement?.[key], payload.statement[key], `${slug} has a different ${key}`);
  }
  assert.deepEqual(entry.config?.supportedLanguages, payload.languages, `${slug} has different languages`);
  assert.deepEqual(entry.config?.starterCode, payload.starterCode, `${slug} has different starter code`);
  assert.deepEqual(entry.config?.referenceSolution, payload.referenceSolution, `${slug} has a different solution`);
  // Compare large test inputs without printing their contents on failure.
  const fields = ({ input, output, isHidden, explanation, weight }) => [input, output, isHidden, explanation, weight];
  const storedCases = entry.testCases?.cases ?? [];
  assert.equal(storedCases.length, payload.testCases.cases.length, `${slug} has a different case count`);
  for (const [index, testCase] of storedCases.entries()) {
    assert(JSON.stringify(fields(testCase)) === JSON.stringify(fields(payload.testCases.cases[index])),
      `${slug} case ${index + 1} differs from the import`);
  }
}

async function main() {
  const mode = process.argv[2];
  assert(['--verify', '--publish'].includes(mode), 'Use --verify or --publish.');
  verifyFixtures();
  if (mode === '--publish') await publishProblems();
}

main().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
