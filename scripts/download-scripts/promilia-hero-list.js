// 来源：https://promilia.wiki/hero
// 该站点是《蓝色星原：旅谣》的非官方资料站。
// 上传到“脚本管理”时填写：
//   入口链接：https://promilia.wiki/hero
//   允许域名：promilia.wiki
//
// 每个角色生成一个组，并返回站点提供的头像与完整立绘（如果存在）。

function extensionOf(image, fallback) {
  const contentType = String(image.contentType || "").toLowerCase();
  if (contentType.includes("png")) return "png";
  if (contentType.includes("jpeg") || contentType.includes("jpg")) return "jpg";
  if (contentType.includes("webp")) return "webp";

  const match = /\.([a-zA-Z0-9]+)(?:[?#]|$)/.exec(String(image.url || ""));
  if (match) {
    const ext = match[1].toLowerCase();
    return ext === "jpeg" ? "jpg" : ext;
  }
  return fallback;
}

function safeFileBase(name) {
  return String(name).replace(/[\\/:*?"<>|]/g, "_").trim();
}

export default async function plan(ctx) {
  const html = await ctx.fetchText(ctx.link);
  const cards = ctx.select(html, "a[data-hero-id]");
  const groups = [];

  for (const card of cards) {
    const id = card.attrs["data-hero-id"];
    const headings = ctx.select(card.html, "h2");
    const title = headings.length > 0 ? headings[0].text.trim() : "";
    if (!id || !title) continue;

    const detailUrl = ctx.resolveUrl(
      ctx.link,
      "/content/v2/details/hero/" + id + ".json.gz"
    );
    const detail = await ctx.fetchJson(detailUrl);
    const images = [];
    const base = safeFileBase(title);

    if (detail.image && detail.image.url) {
      const ext = extensionOf(detail.image, "webp");
      images.push({
        url: ctx.resolveUrl(detailUrl, detail.image.url),
        fileName: base + "-头像." + ext,
      });
    }
    if (detail.heroFullImage && detail.heroFullImage.url) {
      const ext = extensionOf(detail.heroFullImage, "webp");
      images.push({
        url: ctx.resolveUrl(detailUrl, detail.heroFullImage.url),
        fileName: base + "-立绘." + ext,
      });
    }

    groups.push({ name: title, images });
  }

  return {
    schemaVersion: 1,
    title: "蓝色星原角色列表（" + groups.length + "）",
    notes:
      "来源：星原档案室（promilia.wiki，非官方资料站）。共解析 " +
      groups.length +
      " 名角色，每个角色下载站点提供的头像与立绘。",
    groups,
  };
}
