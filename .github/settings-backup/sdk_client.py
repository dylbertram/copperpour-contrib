"""Hold a Copperpour connection open with the official MCP Python SDK.

usage: sdk_client.py copperpour.exe FOLDER   (each input line asks for the tools again)
"""

import json
import sys

import anyio
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def main():
    async with stdio_client(StdioServerParameters(command=sys.argv[1], cwd=sys.argv[2])) as (read, write):
        async with ClientSession(read, write) as session:
            hello = await session.initialize()
            server = {"name": hello.serverInfo.name, "version": hello.serverInfo.version}
            while True:
                tools = await session.list_tools()
                print(json.dumps({"server": server, "tools": len(tools.tools)}), flush=True)
                if not await anyio.to_thread.run_sync(sys.stdin.readline):
                    return


anyio.run(main)
