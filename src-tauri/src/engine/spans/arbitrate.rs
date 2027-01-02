//! Span 优先级定义、数据结构与重叠仲裁。

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SpanPriority {
    Editable = 0,
    SemanticAtomic = 1,
    OpaqueStructure = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpanKind {
    EditableText,
    ChemicalFormula,
    Measurement,
    Temperature,
    ScientificUnit,
    MathExpression,
    InlineCode,
    MarkdownLink,
    Url,
    Email,
    InlineHtml,
    HardBreak,
    HtmlBlock,
    FencedCode,
    FrontMatter,
    HtmlComment,
    ReferenceDefinition,
    IndentedCode,
    TableSeparator,
    LatexMath,
    TypstMath,
    ObsidianWikilink,
    MarkdownFootnote,
    MarkdownCallout,
}

impl SpanKind {
    pub(crate) fn priority(self) -> SpanPriority {
        match self {
            Self::EditableText => SpanPriority::Editable,
            Self::ChemicalFormula
            | Self::Measurement
            | Self::Temperature
            | Self::ScientificUnit
            | Self::MathExpression => SpanPriority::SemanticAtomic,
            Self::InlineCode
            | Self::MarkdownLink
            | Self::Url
            | Self::Email
            | Self::InlineHtml
            | Self::HardBreak
            | Self::HtmlBlock
            | Self::FencedCode
            | Self::FrontMatter
            | Self::HtmlComment
            | Self::ReferenceDefinition
            | Self::IndentedCode
            | Self::TableSeparator
            | Self::LatexMath
            | Self::TypstMath
            | Self::ObsidianWikilink
            | Self::MarkdownFootnote
            | Self::MarkdownCallout => SpanPriority::OpaqueStructure,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TextSpan {
    pub start: usize,
    pub end: usize,
    pub kind: SpanKind,
    pub priority: SpanPriority,
}

impl TextSpan {
    pub(crate) fn new(start: usize, end: usize, kind: SpanKind) -> Option<Self> {
        (start < end).then_some(Self {
            start,
            end,
            priority: kind.priority(),
            kind,
        })
    }

    pub(crate) fn len(self) -> usize {
        self.end - self.start
    }

    fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// 以“优先级高 > 同优先级更长 > 更早出现”为规则选择不重叠 span。
pub(crate) fn arbitrate_spans(mut candidates: Vec<TextSpan>) -> Vec<TextSpan> {
    candidates.sort_by_key(|span| {
        (
            std::cmp::Reverse(span.priority),
            span.start,
            std::cmp::Reverse(span.len()),
        )
    });

    // accepted 始终按 start 排序；候选按优先级/起点/长度排序，
    // 因此只需检查插入点两侧的相邻 span。已接受 span 彼此不重叠，
    // 任意更远的 span 不可能与当前候选发生交集。
    let mut accepted: Vec<TextSpan> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let insertion = accepted
            .binary_search_by_key(&candidate.start, |span| span.start)
            .unwrap_or_else(|index| index);
        let overlaps_previous = insertion
            .checked_sub(1)
            .and_then(|index| accepted.get(index))
            .is_some_and(|span| span.overlaps(candidate));
        let overlaps_next = accepted
            .get(insertion)
            .is_some_and(|span| span.overlaps(candidate));
        if !overlaps_previous && !overlaps_next {
            accepted.insert(insertion, candidate);
        }
    }
    accepted
}
