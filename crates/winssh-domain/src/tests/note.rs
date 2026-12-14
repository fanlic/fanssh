    use super::*;

    fn note(body: &str) -> Note {
        Note {
            id: "note-1".into(),
            title: "生产环境的 Redis".into(),
            category: NoteCategory::Server,
            body: body.into(),
            tags: vec!["redis".into(), "生产".into()],
        }
    }

    #[test]
    fn categories_round_trip_through_the_column() {
        for category in NoteCategory::ALL {
            assert_eq!(
                NoteCategory::from_str_or_default(category.as_str()),
                category
            );
            assert_eq!(NoteCategory::from_index(category.index()), category);
        }
        // 老数据里的别名与认不出的值都不 panic，落到合理的档位。
        assert_eq!(NoteCategory::from_str_or_default("host"), NoteCategory::Server);
        assert_eq!(NoteCategory::from_str_or_default("cmd"), NoteCategory::Command);
        assert_eq!(NoteCategory::from_str_or_default("debug"), NoteCategory::Troubleshooting);
        assert_eq!(NoteCategory::from_str_or_default("说不清"), NoteCategory::General);
        assert_eq!(NoteCategory::from_str_or_default(""), NoteCategory::General);
    }

    #[test]
    fn the_preview_says_when_there_are_more_lines() {
        assert_eq!(note("一行正文").preview(), "一行正文");
        assert_eq!(note("第一行\n第二行\n第三行").preview(), "第一行 …");
        assert_eq!(note("").preview(), "");
    }

    #[test]
    fn search_looks_at_the_title_body_and_tags() {
        let note = note("端口 6379，只读账号见保险箱");
        assert!(note.matches(""));
        assert!(note.matches("Redis"), "标题，且不分大小写");
        assert!(note.matches("6379"), "正文");
        assert!(note.matches("生产"), "标签");
        assert!(!note.matches("mongodb"));
    }

    #[test]
    fn tags_round_trip() {
        let tags: Vec<SharedString> = vec!["redis".into(), "生产, 核心".into()];
        assert_eq!(decode_tags(&encode_tags(&tags)), tags);
        assert!(encode_tags(&[]).is_empty());
        assert!(decode_tags("").is_empty());
        assert!(decode_tags("{ 这不是 json").is_empty());
    }
