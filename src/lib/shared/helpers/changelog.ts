export interface ChangelogItem {
  text: string;
  subitems: string[];
}

export interface ChangelogSection {
  heading: string | null;
  items: ChangelogItem[];
}

export interface ChangelogRelease {
  version: string;
  date: string | null;
  sections: ChangelogSection[];
}

export interface TextSpan {
  type: "text" | "bold" | "code";
  value: string;
}

const RELEASE_HEADING_RE = /^#{2,3}\s+\[([^\]]+)\](?:\s*-\s*(.+))?$/;
const SUBHEADING_RE = /^#{3,4}\s+(.+)$/;
const TOP_BULLET_RE = /^-\s+(.+)$/;
const NESTED_BULLET_RE = /^\s{2,}-\s+(.+)$/;
const INLINE_TOKEN_RE = /(\*\*[^*]+\*\*|`[^`]+`)/g;

export function parseLatestChangelog(markdown: string): ChangelogRelease | null {
  const lines = markdown.split(/\r?\n/);

  let version: string | null = null;
  let date: string | null = null;
  const sections: ChangelogSection[] = [];
  let currentSection: ChangelogSection | null = null;

  const ensureSection = (heading: string | null): ChangelogSection => {
    if (!currentSection || currentSection.heading !== heading) {
      currentSection = { heading, items: [] };
      sections.push(currentSection);
    }
    return currentSection;
  };

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();

    const releaseMatch = trimmed.match(RELEASE_HEADING_RE);
    if (releaseMatch) {
      if (version !== null) {
        break;
      }
      version = releaseMatch[1].trim();
      date = releaseMatch[2]?.trim() || null;
      continue;
    }

    if (version === null) {
      continue;
    }

    if (!trimmed) {
      continue;
    }

    const subheadingMatch = trimmed.match(SUBHEADING_RE);
    if (subheadingMatch) {
      currentSection = {
        heading: subheadingMatch[1].trim(),
        items: [],
      };
      sections.push(currentSection);
      continue;
    }

    const nestedMatch = rawLine.match(NESTED_BULLET_RE);
    if (nestedMatch) {
      const section = currentSection ?? ensureSection(null);
      const lastItem = section.items.at(-1);
      if (lastItem) {
        lastItem.subitems.push(nestedMatch[1].trim());
      } else {
        section.items.push({ text: nestedMatch[1].trim(), subitems: [] });
      }
      continue;
    }

    const topBulletMatch = trimmed.match(TOP_BULLET_RE);
    if (topBulletMatch) {
      const section = currentSection ?? ensureSection(null);
      section.items.push({ text: topBulletMatch[1].trim(), subitems: [] });
    }
  }

  if (version === null) {
    return null;
  }

  return {
    version,
    date,
    sections: sections.filter((section) => section.items.length > 0),
  };
}

export function tokenizeInlineMarkdown(input: string): TextSpan[] {
  const spans: TextSpan[] = [];
  let lastIndex = 0;

  for (const match of input.matchAll(INLINE_TOKEN_RE)) {
    const index = match.index ?? 0;
    if (index > lastIndex) {
      spans.push({ type: "text", value: input.slice(lastIndex, index) });
    }

    const token = match[0];
    if (token.startsWith("**") && token.endsWith("**")) {
      spans.push({ type: "bold", value: token.slice(2, -2) });
    } else if (token.startsWith("`") && token.endsWith("`")) {
      spans.push({ type: "code", value: token.slice(1, -1) });
    } else {
      spans.push({ type: "text", value: token });
    }

    lastIndex = index + token.length;
  }

  if (lastIndex < input.length) {
    spans.push({ type: "text", value: input.slice(lastIndex) });
  }

  return spans;
}
