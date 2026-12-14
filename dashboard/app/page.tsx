"use client";

import { useQuery } from "@tanstack/react-query";

export default function Home() {
  const { data } = useQuery<string>({
    queryKey: ["status"],
    queryFn: async () => "ready",
  });

  return <h1>Haltwire: {data ?? "loading"}</h1>;
}