const labels: Record<string, string> = {
  default: "服务默认",
  dynamic: "动态",
  off: "关闭思考",
  on: "开启思考",
  low: "快速",
  medium: "标准",
  high: "深入",
  xhigh: "最高",
  max: "最高",
};
export function effortLabel(level: string, deepseek = false) {
  if (deepseek && level === "high") return "深度";
  return labels[level] ?? level;
}
