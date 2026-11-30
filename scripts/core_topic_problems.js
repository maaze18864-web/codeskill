const problems = [
  {
    title: 'Longest Green Trail',
    slug: 'longest-green-trail',
    difficulty: 'Medium',
    categories: ['Arrays & Strings', 'Arrays', 'Strings'],
    tags: ['sliding window', 'two pointers'],
    description: 'A trail is marked with G for green and A for amber. Your crew can repaint at most k amber markers. Find the length of the longest contiguous part of the trail that can become entirely green.',
    input: 'The first line contains n and k. The second line contains a string of n characters from G and A.',
    output: 'Print the maximum length. Print 0 when no nonempty part can become entirely green.',
    constraints: '1 ≤ n ≤ 200,000. 0 ≤ k ≤ n.',
    samples: [
      ['7 1\nGGAGGAA', '5', 'Repaint the third marker to make the first five markers green.'],
      ['4 0\nAAAA', '0', 'Every marker is amber and repainting is unavailable.'],
    ],
    hidden: [
      ['1 0\nG', '1'], ['1 1\nA', '1'], ['6 2\nAAAAAA', '2'],
      ['8 0\nGAGGGAGG', '3'], ['8 2\nAGAAGGGG', '7'], ['4 4\nAAAA', '4'],
      [`4096 1\n${'GA'.repeat(2048)}`, '3'],
    ],
    solution: `import sys

n, k = map(int, sys.stdin.readline().split())
trail = sys.stdin.readline().strip()
left = amber = best = 0
for right, marker in enumerate(trail):
    amber += marker == 'A'
    while amber > k:
        amber -= trail[left] == 'A'
        left += 1
    best = max(best, right - left + 1)
print(best)
`,
  },
  {
    title: 'First Unmatched Badge',
    slug: 'first-unmatched-badge',
    difficulty: 'Easy',
    categories: ['Hash Maps & Sets'],
    tags: ['frequency counting', 'hash map'],
    description: 'A badge scanner logs IDs in order. An ID is unmatched if it appears exactly once in the entire log. Return the first unmatched ID in scan order.',
    input: 'The first line contains n. The next line has n space-separated badge IDs.',
    output: 'Print the earliest ID with exactly one occurrence, or NONE if every ID occurs at least twice.',
    constraints: '1 ≤ n ≤ 100,000. Each ID contains 1–12 lowercase ASCII letters or digits. IDs are case-sensitive and may include leading zeroes.',
    samples: [
      ['7\na3 r7 a3 p9 r7 t0 p9', 't0', 'Only t0 appears once.'],
      ['5\nz9 a1 p2 a1 z9', 'p2', 'Ignore all copies of IDs that repeat.'],
    ],
    hidden: [
      ['1\na', 'a'], ['4\na b b a', 'NONE'], ['5\nz b a b a', 'z'],
      ['4\n001 1 01 001', '1'], ['6\nz q c z q x', 'c'], ['5\na a a a a', 'NONE'],
    ],
    solution: `import sys
from collections import Counter

tokens = sys.stdin.read().split()
badges = tokens[1:]
counts = Counter(badges)
print(next((badge for badge in badges if counts[badge] == 1), 'NONE'))
`,
  },
  {
    title: 'Find the Loop in a Service Chain',
    slug: 'find-the-loop-in-a-service-chain',
    difficulty: 'Medium',
    categories: ['Linked Lists'],
    tags: ['cycle detection', 'two pointers'],
    description: 'A technician follows a single chain of work orders starting at head. Each order points to its successor, or to -1 if the chain stops. If following the chain loops, report the first node where the loop begins and the number of nodes in it. Ignore nodes unreachable from head.',
    input: 'The first line contains n and head. The next line contains n integers. The ith integer is the successor of node i, with nodes numbered from 0.',
    output: 'Print the loop entry and the loop length separated by a space. If the chain stops, print -1 0.',
    constraints: '1 ≤ n ≤ 200,000. head and every successor belong to {-1, 0, …, n−1}. A head of -1 represents an empty chain.',
    samples: [
      ['5 0\n1 3 -1 4 3', '3 2', 'The chain is 0 → 1 → 3 → 4 → 3. The loop begins at 3 and includes 3 and 4.'],
      ['4 2\n0 3 -1 1', '-1 0', 'The head stops immediately. Loops outside the chain do not count.'],
    ],
    hidden: [
      ['1 0\n0', '0 1'], ['1 0\n-1', '-1 0'], ['3 -1\n1 2 0', '-1 0'],
      ['4 1\n1 2 3 0', '1 4'], ['6 4\n2 -1 5 0 3 2', '2 2'], ['5 0\n4 -1 0 3 1', '-1 0'],
    ],
    solution: `import sys

n, head, *link = map(int, sys.stdin.read().split())
slow = fast = head
while fast != -1 and link[fast] != -1:
    slow = link[slow]
    fast = link[link[fast]]
    if slow == fast:
        entry = head
        while entry != slow:
            entry = link[entry]
            slow = link[slow]
        length = 1
        node = link[entry]
        while node != entry:
            length += 1
            node = link[node]
        print(entry, length)
        break
else:
    print(-1, 0)
`,
  },
  {
    title: 'Workshop Service Desk',
    slug: 'workshop-service-desk',
    difficulty: 'Easy',
    categories: ['Stacks & Queues'],
    tags: ['stack', 'queue', 'simulation'],
    description: 'A repair desk keeps two lists. R id adds a regular request to the back of its queue. U id adds an urgent request to the top of its stack. S serves the newest waiting urgent request, or the oldest waiting regular request if no urgent requests are waiting. Each S prints the request it removes.',
    input: 'The first line contains n. The next n lines contain R id, U id, or S. There is at least one S command.',
    output: 'For each S, print the served ID on its own line. Print -1 if both lists are empty.',
    constraints: '1 ≤ n ≤ 200,000. Each request ID is an integer from 1 to 10⁹. Multiple requests may have the same ID.',
    samples: [
      ['8\nR 11\nR 12\nU 20\nU 21\nS\nS\nS\nS', '21\n20\n11\n12', 'Urgent requests are served last-in first-out, then regular requests first-in first-out.'],
      ['4\nS\nR 5\nS\nS', '-1\n5\n-1', 'An empty desk reports -1.'],
    ],
    hidden: [
      ['1\nS', '-1'], ['4\nU 2\nR 1\nS\nS', '2\n1'],
      ['6\nR 2\nS\nR 3\nU 4\nS\nS', '2\n4\n3'],
      ['4\nU 5\nU 5\nS\nS', '5\n5'], ['5\nR 7\nR 8\nS\nR 9\nS', '7\n8'],
      ['3\nS\nS\nS', '-1\n-1\n-1'],
    ],
    solution: `import sys
from collections import deque

regular = deque()
urgent = []
first_line = sys.stdin.readline()
for _ in range(int(first_line)):
    parts = sys.stdin.readline().split()
    if parts[0] == 'R':
        regular.append(parts[1])
    elif parts[0] == 'U':
        urgent.append(parts[1])
    else:
        print(urgent.pop() if urgent else regular.popleft() if regular else -1)
`,
  },
  {
    title: 'Signal Prefix Directory',
    slug: 'signal-prefix-directory',
    difficulty: 'Medium',
    categories: ['Trees & Tries', 'Trees'],
    tags: ['trie', 'prefix queries'],
    description: 'A radio directory stores one call sign per registered transmitter. For each queried prefix, count how many registered call signs begin with it. Identical call signs represent separate registrations and count separately.',
    input: 'The first line contains n and q. The next n lines contain one call sign each, and the following q lines contain one prefix each.',
    output: 'Print the matching count for each prefix, one per line.',
    constraints: '1 ≤ n, q ≤ 100,000. Each call sign and prefix is nonempty and contains lowercase ASCII letters only. Their combined length is at most 200,000.',
    samples: [
      ['5 4\nradio\nradar\nradar\nrelay\nreed\nra\nradar\nre\nx', '3\n2\n2\n0', 'ra matches three registrations, including two copies of radar.'],
      ['2 2\na\nab\na\nab', '2\n1', 'A call sign can be both a complete match and a prefix of a longer sign.'],
    ],
    hidden: [
      ['1 2\nnet\nnetwork\nn','0\n1'], ['3 3\nx\nx\nx\nx\ny\nxx','3\n0\n0'],
      ['4 3\na\nb\nc\na\na\nb\nd','2\n1\n0'], ['3 4\nalpha\nalps\nal\na\nalp\nalpha\nalpsx','3\n2\n1\n0'],
      ['1 1\nz\nz','1'], ['2 2\naa\naaa\naaa\nb','1\n0'],
    ],
    solution: `import sys

n, q = map(int, sys.stdin.readline().split())
edges = [{}]
counts = [0]
for _ in range(n):
    node = 0
    for char in sys.stdin.readline().strip():
        if char not in edges[node]:
            edges[node][char] = len(edges)
            edges.append({})
            counts.append(0)
        node = edges[node][char]
        counts[node] += 1
for _ in range(q):
    node = 0
    for char in sys.stdin.readline().strip():
        node = edges[node].get(char, -1)
        if node == -1:
            break
    print(counts[node] if node != -1 else 0)
`,
  },
  {
    title: 'The One Closed Shortcut',
    slug: 'the-one-closed-shortcut',
    difficulty: 'Medium',
    categories: ['Graphs'],
    tags: ['breadth-first search', 'graph state'],
    description: 'A park map has open and closed paths. You hold a pass that lets you use at most one closed path. Each path takes one minute in either direction. Find the minimum time to walk from s to t.',
    input: 'The first line contains n, m, s, and t. Each of the next m lines contains u v c, where c = 0 means open and c = 1 means closed. Nodes are numbered from 1.',
    output: 'Print the minimum number of paths needed, or -1 if no valid route exists.',
    constraints: '1 ≤ n ≤ 100,000. 0 ≤ m ≤ 200,000. 1 ≤ s, t, u, v ≤ n. u ≠ v. Parallel paths are permitted.',
    samples: [
      ['5 5 1 5\n1 2 0\n2 3 0\n3 4 0\n4 5 0\n2 5 1', '2', 'Take the open path to 2 and use the pass on the path from 2 to 5.'],
      ['3 2 1 3\n1 2 1\n2 3 1', '-1', 'The only route requires two closed paths.'],
    ],
    hidden: [
      ['1 0 1 1','0'], ['2 0 1 2','-1'], ['2 1 2 1\n1 2 1','1'],
      ['4 4 1 4\n1 2 1\n1 3 0\n3 2 0\n2 4 1','3'],
      ['4 4 1 4\n1 2 1\n1 2 0\n2 3 0\n3 4 1','3'],
      ['5 4 1 5\n1 2 0\n2 3 1\n3 4 0\n4 5 0','4'],
    ],
    solution: `import sys
from collections import deque

read = sys.stdin.buffer.readline
n, m, start, target = map(int, read().split())
graph = [[] for _ in range(n + 1)]
for _ in range(m):
    u, v, closed = map(int, read().split())
    graph[u].append((v, closed))
    graph[v].append((u, closed))
seen = [bytearray(n + 1), bytearray(n + 1)]
seen[0][start] = 1
queue = deque([(start, 0, 0)])
while queue:
    node, used, distance = queue.popleft()
    if node == target:
        print(distance)
        break
    for neighbor, closed in graph[node]:
        next_used = used + closed
        if next_used <= 1 and not seen[next_used][neighbor]:
            seen[next_used][neighbor] = 1
            queue.append((neighbor, next_used, distance + 1))
else:
    print(-1)
`,
  },
  {
    title: 'Festival Stall Vouchers',
    slug: 'festival-stall-vouchers',
    difficulty: 'Medium',
    categories: ['Dynamic Programming'],
    tags: ['dynamic programming', 'nonadjacent selection'],
    description: 'A row of festival stalls offers voucher values that can be positive or negative. You may claim at most k vouchers and cannot claim vouchers from adjacent stalls. Find the greatest total value. Claiming none gives a value of zero.',
    input: 'The first line contains n and k. The second line contains n space-separated voucher values in stall order.',
    output: 'Print the maximum total value.',
    constraints: '1 ≤ n ≤ 2,000. 0 ≤ k ≤ min(n, 50). Each value is an integer between −10⁹ and 10⁹.',
    samples: [
      ['6 2\n8 4 9 3 6 10', '19', 'Take vouchers 9 and 10 from the third and sixth stalls.'],
      ['3 2\n-1 -6 -2', '0', 'Claiming nothing is better than using a negative voucher.'],
    ],
    hidden: [
      ['1 1\n9','9'], ['4 0\n9 8 7 6','0'], ['5 1\n3 20 8 20 4','20'],
      ['5 5\n9 12 -5 14 3','26'], ['3 3\n1000000000 0 1000000000','2000000000'],
      ['7 3\n10 13 1 13 10 13 1','39'], ['4 2\n2 8 9 2','11'],
    ],
    solution: `import sys

n, k, *values = map(int, sys.stdin.read().split())
two_back = [0] * (k + 1)
previous = [0] * (k + 1)
for value in values:
    current = [0] * (k + 1)
    for budget in range(1, k + 1):
        current[budget] = max(previous[budget], value + two_back[budget - 1])
    two_back, previous = previous, current
print(previous[k])
`,
  },
  {
    title: 'Book the Most Workshops',
    slug: 'book-the-most-workshops',
    difficulty: 'Easy',
    categories: ['Algorithms'],
    tags: ['greedy', 'sorting', 'interval scheduling'],
    description: 'A venue has one workshop room. Every workshop has a fixed start and end time. After hosting a workshop, the room needs g minutes to reset before the next workshop can start. Find the largest number of workshops that fit in the room.',
    input: 'The first line contains n and g. Each of the next n lines contains a start time and an end time in minutes.',
    output: 'Print the maximum number of workshops that can be hosted. The room is initially ready, and a workshop can start exactly when the previous reset ends.',
    constraints: '1 ≤ n ≤ 200,000. 0 ≤ g ≤ 10⁹. Each workshop has 0 ≤ start < end ≤ 10⁹.',
    samples: [
      ['5 1\n0 2\n2 4\n3 5\n5 7\n6 8', '3', 'Host the workshops at [0,2], [3,5], and [6,8].'],
      ['3 0\n0 10\n0 3\n3 5', '2', 'With no reset delay, the two shorter workshops can run back to back.'],
    ],
    hidden: [
      ['1 100\n0 1','1'], ['3 15\n0 2\n5 7\n10 13','1'],
      ['5 0\n8 9\n0 2\n2 3\n3 8\n8 9','4'],
      ['4 2\n0 1\n2 3\n3 4\n6 7','3'], ['3 0\n5 10\n1 10\n9 10','1'],
      ['3 1000000000\n0 1\n999999998 999999999\n999999999 1000000000','1'],
    ],
    solution: `import sys

read = sys.stdin.buffer.readline
n, gap = map(int, read().split())
workshops = [tuple(map(int, read().split())) for _ in range(n)]
ready = count = 0
for start, end in sorted(workshops, key=lambda workshop: workshop[1]):
    if start >= ready:
        ready = end + gap
        count += 1
print(count)
`,
  },
];

module.exports = problems;
