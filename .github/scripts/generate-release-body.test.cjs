const assert = require("node:assert/strict");
const { test } = require("node:test");
const { Octokit } = require("octokit");
require("ts-node/register");
const { getCommitAndLabels } = require("./generate-release-body.ts");

const owner = "AstarNetwork";
const repo = "Astar";
const previousTag = "v1.0.0";
const newTag = "v2.0.0";

for (const [count, expectedPages] of [
  [0, [1]],
  [1, [1]],
  [99, [1]],
  [100, [1]],
  [101, [1, 2]],
  [250, [1, 2, 3]],
]) {
  test(`collects ${count} commits in order from the compare API`, async () => {
    const expectedCommits = Array.from({ length: count }, (_, index) => ({
      sha: (index + 1).toString(16).padStart(40, "0"),
      commit: {
        message: index === count - 1 ? "Last change (#42)" : `Change ${index + 1}`,
      },
    }));
    const pr = { number: 42, title: "Last change", labels: [{ name: "client" }] };
    const pages = [];
    const pullRequests = [];
    const octokit = new Octokit({
      request: {
        async fetch(input) {
          const url = new URL(input);
          if (url.pathname === `/repos/${owner}/${repo}/pulls/42`) {
            pullRequests.push(42);
            return Response.json(pr);
          }

          assert.equal(url.pathname, `/repos/${owner}/${repo}/compare/${previousTag}...${newTag}`);
          const page = Number(url.searchParams.get("page") ?? 1);
          assert.equal(url.searchParams.get("per_page"), "100");
          pages.push(page);
          const end = page * 100;
          const headers = {};
          if (end < count) {
            url.searchParams.set("page", String(page + 1));
            headers.link = `<${url}>; rel="next"`;
          }

          return Response.json(
            { total_commits: count, commits: expectedCommits.slice(end - 100, end) },
            { headers }
          );
        },
      },
    });

    const { commits, prByLabels } = await getCommitAndLabels(octokit, owner, repo, previousTag, newTag);
    assert.deepEqual(pages, expectedPages);
    assert.deepEqual(commits, expectedCommits);
    assert.deepEqual(pullRequests, count ? [42] : []);
    assert.deepEqual(prByLabels, count ? { client: [pr] } : {});
  });
}
