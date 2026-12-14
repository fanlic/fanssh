    use super::*;

    async fn service() -> NoteService {
        NoteService::in_memory().await.unwrap()
    }

    fn draft(title: &str) -> NoteDraft {
        NoteDraft {
            title: title.into(),
            category: NoteCategory::Server,
            body: "端口 6379，只读账号见保险箱".into(),
            tags: vec!["redis".into(), "生产".into()],
        }
    }

    #[test]
    fn insert_assigns_an_id_and_reads_back_whole() {
        db::runtime().block_on(async {
            let service = service().await;
            let saved = service.insert(draft("生产环境的 Redis")).await.unwrap();
            assert!(!saved.id.is_empty());

            let all = service.load_all().await.unwrap();
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].title, "生产环境的 Redis");
            assert_eq!(all[0].category, NoteCategory::Server);
            assert_eq!(all[0].body, "端口 6379，只读账号见保险箱");
            assert_eq!(all[0].tags, vec!["redis", "生产"]);
        });
    }

    /// 多行正文要一个字节不差地存回来 —— 少一个换行，分段就变了。
    #[test]
    fn a_multi_line_body_survives_the_round_trip() {
        const BODY: &str = "第一步：登录跳板机\n第二步：切到 root\n第三步：执行 systemctl restart app";
        db::runtime().block_on(async {
            let service = service().await;
            service
                .insert(NoteDraft {
                    title: "部署步骤".into(),
                    body: BODY.into(),
                    ..Default::default()
                })
                .await
                .unwrap();

            let all = service.load_all().await.unwrap();
            assert_eq!(all[0].body.to_string(), BODY);
        });
    }

    /// 改一条笔记不该让它在列表里跳位置：列表按**建档**时间倒序排，
    /// 而更新只动"上次改动"那一列。
    #[test]
    fn updating_does_not_reorder_the_list() {
        db::runtime().block_on(async {
            let service = service().await;
            let first = service.insert(draft("甲")).await.unwrap();
            service.insert(draft("乙")).await.unwrap();
            let before: Vec<String> = service
                .load_all()
                .await
                .unwrap()
                .iter()
                .map(|note| note.title.to_string())
                .collect();
            assert_eq!(before, vec!["乙".to_string(), "甲".to_string()]);

            let mut edited = draft("甲");
            edited.body = "改过了".into();
            let updated = service.update(&first.id, edited).await.unwrap();
            assert_eq!(updated.body.to_string(), "改过了");

            let after = service.load_all().await.unwrap();
            assert_eq!(after.len(), 2, "更新不该多出一条");
            assert_eq!(
                after
                    .iter()
                    .map(|note| note.title.to_string())
                    .collect::<Vec<_>>(),
                before,
                "改一条笔记把它顶到了列表最前面"
            );
        });
    }

    #[test]
    fn missing_records_are_reported_not_silently_ignored() {
        db::runtime().block_on(async {
            let service = service().await;
            assert!(service.update("nope", draft("x")).await.is_err());
            assert!(service.delete("nope").await.is_err());
        });
    }

    #[test]
    fn delete_removes_only_that_one() {
        db::runtime().block_on(async {
            let service = service().await;
            let first = service.insert(draft("甲")).await.unwrap();
            service.insert(draft("乙")).await.unwrap();

            service.delete(&first.id).await.unwrap();

            let all = service.load_all().await.unwrap();
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].title, "乙");
        });
    }

    #[test]
    fn ids_survive_cjk_titles() {
        assert!(next_note_id("清理磁盘").starts_with("note-"));
        assert!(next_note_id("redis config").starts_with("redisconfig-"));
    }
