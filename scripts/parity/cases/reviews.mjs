import { APP, c, get, post } from "../lib.mjs";

const reviews = `${APP}/reviews`;
const review = (id) => ({
  reviewId: id,
  authorName: "Ada",
  comments: [{ userComment: { text: "Great", starRating: 5 } }],
});

export default [
  c("list_reviews", {}, [get(reviews, { reviews: [review("r1")] })]),
  c(
    "list_reviews",
    { limit: 3, translation_language: "en" },
    [
      get(reviews, [
        { reviews: [review("r1"), review("r2")], tokenPagination: { nextPageToken: "page2" } },
        { reviews: [review("r3"), review("r4")] },
      ]),
    ],
    "pagination and truncation",
  ),
  c(
    "list_reviews",
    { package_name: "com.other.app" },
    [get("/androidpublisher/v3/applications/com.other.app/reviews", {})],
    "package override",
  ),
  c(
    "get_review",
    { review_id: "r 1/x" },
    [get(`${reviews}/r%201%2Fx`, review("r1"))],
    "id is url-encoded",
  ),
  c("get_review", { review_id: "r1", translation_language: "de" }, [
    get(`${reviews}/r1`, review("r1")),
  ]),
  c("reply_to_review", { review_id: "r1", reply_text: "Thanks!" }, [
    post(`${reviews}/r1:reply`, { result: { replyText: "Thanks!", lastEdited: { seconds: "1" } } }),
  ]),
  c(
    "reply_to_review",
    { review_id: "r1", reply_text: "x" },
    [post(`${reviews}/r1:reply`, { status: 403, body: "no" })],
    "upstream error",
  ),
];
