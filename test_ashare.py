import sys
import os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from data_downloader import DataDownloader

print("=" * 60)
print("测试 Ashare 数据源")
print("=" * 60)

downloader = DataDownloader('ashare')

# 测试用例
test_cases = [
    ('600519', '1min', 5, '贵州茅台 1分钟'),
    ('600519', '5min', 5, '贵州茅台 5分钟'),
    ('300059', '1min', 5, '东方财富 1分钟'),
    ('511380', '1min', 5, '国债ETF 1分钟'),
]

for symbol, interval, count, desc in test_cases:
    print(f"\n--- 测试 {desc} ---")
    result = downloader.download_klines(symbol, interval, count=count)
    print(f"成功: {result.get('success')}")
    print(f"消息: {result.get('message')}")
    if result.get('success'):
        print(f"数据条数: {result.get('count')}")
        if result.get('data') and len(result['data']) > 0:
            print(f"示例数据: {result['data'][0]}")
    if result.get('traceback'):
        print(f"错误详情: {result['traceback']}")
